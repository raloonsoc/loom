mod actions;
mod best_result;
mod chips;
mod entries;
mod footer;
mod results;
mod rows;
mod search;
mod view;

#[cfg(test)]
pub(in crate::shell) use rows::ALBUM_ROW_PREFIX;

#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::time::Duration;

use loom_domain::{AlbumId, ArtistId, CoverArtId, SearchQuery, Track, TrackCount};
use rune::{El, RetainedRegion, TextEdit, Tx};

use entries::{Entry, Filter, Found, Line, lines};
use view::PALETTE_INPUT_ID;

use super::Shell;
use crate::ActiveTheme;
use crate::CoverArea;
use crate::background::Task;

const PALETTE_COVER_AREA: CoverArea = CoverArea::new("command-palette");

#[derive(Default)]
enum Results {
    #[default]
    Idle,
    Searching,
    Ready {
        query: SearchQuery,
        found: Found,
    },
    Failed,
}

#[derive(Default)]
pub(crate) struct CommandPalette {
    input: TextEdit,
    open: bool,
    results: Results,
    filter: Filter,
    selected: usize,
    generation: u64,
    latency: Option<Duration>,
    track_count: Option<TrackCount>,
    track_count_requested: bool,
    pending: Option<Task>,
    counting: Option<Task>,
    region: RetainedRegion,
}

enum Prepared {
    Play(Vec<Track>, usize),
    Album(AlbumId),
    Artist(ArtistId),
    Lyrics(Box<Track>, Duration),
}

impl CommandPalette {
    fn found(&self) -> Option<&Found> {
        match &self.results {
            Results::Ready { found, .. } => Some(found),
            Results::Idle | Results::Searching | Results::Failed => None,
        }
    }

    fn entries(&self) -> Vec<Entry> {
        self.found()
            .map_or_else(Vec::new, |found| entries::entries(found, self.filter))
    }

    fn lines(&self) -> Vec<Line> {
        self.found()
            .map_or_else(Vec::new, |found| lines(found, self.filter))
    }

    fn clamp_selection(&mut self) {
        self.selected = self.selected.min(self.entries().len().saturating_sub(1));
    }

    fn selected_entry(&self) -> Option<Entry> {
        self.entries().get(self.selected).copied()
    }

    fn best_is_selected(&self) -> bool {
        self.found().is_some_and(|found| {
            lines(found, self.filter).into_iter().any(
                |line| matches!(line, Line::Row { top: true, position, .. } if position == self.selected),
            )
        })
    }

    fn best_cover(&self) -> Option<CoverArtId> {
        let found = self.found()?;
        lines(found, self.filter)
            .into_iter()
            .find_map(|line| match line {
                Line::Row {
                    entry, top: true, ..
                } => rows::row_for(found, entry, true)?.cover,
                _ => None,
            })
    }

    fn covers(&self) -> HashSet<CoverArtId> {
        self.found()
            .map_or_else(HashSet::new, |found| rows::covers(found, self.filter))
    }

    #[cfg(test)]
    fn shown_query(&self) -> Option<&SearchQuery> {
        match &self.results {
            Results::Ready { query, .. } => Some(query),
            Results::Idle | Results::Searching | Results::Failed => None,
        }
    }
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme) -> Option<El> {
    shell
        .browser()?
        .palette
        .open
        .then(|| view::render(shell, theme))
}

pub(in crate::shell) fn on_open_command_palette(shell: &mut Shell, tx: &mut Tx) -> bool {
    if shell.open_command_palette(tx) {
        tx.focus(PALETTE_INPUT_ID, false);
    }
    true
}

impl Shell {
    pub(in crate::shell) fn open_command_palette(&mut self, tx: &mut Tx) -> bool {
        self.collapse_now_playing(tx);
        self.close_action_menu();
        let Some(browser) = self.browser_mut() else {
            return false;
        };
        let reopened = browser.palette.open;
        browser.palette.open = true;
        self.load_palette_track_count();
        self.sync_palette_covers();
        reopened
    }

    pub(in crate::shell) fn close_command_palette(&mut self) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.palette.open = false;
        browser.covers.hide(PALETTE_COVER_AREA);
    }

    fn sync_palette_covers(&mut self) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let covers = if browser.palette.open {
            browser.palette.covers()
        } else {
            HashSet::new()
        };
        if covers.is_empty() {
            browser.covers.hide(PALETTE_COVER_AREA);
        } else {
            browser.covers.show(PALETTE_COVER_AREA, covers);
            if let Some(best) = browser.palette.best_cover() {
                browser.covers.request_colors(&best);
            }
        }
    }

    fn set_palette_filter(&mut self, filter: Filter, tx: &mut Tx) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        if browser.palette.filter == filter {
            return;
        }
        browser.palette.filter = filter;
        browser.palette.clamp_selection();
        self.sync_palette_covers();
        self.reveal_palette_selection(tx);
    }

    fn step_palette_filter(&mut self, forward: bool, tx: &mut Tx) {
        let next = {
            let Some(browser) = self.browser_mut() else {
                return;
            };
            let found = browser.palette.found();
            if forward {
                browser.palette.filter.next(found)
            } else {
                browser.palette.filter.previous(found)
            }
        };
        self.set_palette_filter(next, tx);
    }

    fn move_palette_selection(&mut self, step: isize, tx: &mut Tx) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let Some(last) = browser.palette.entries().len().checked_sub(1) else {
            return;
        };
        browser.palette.selected = browser
            .palette
            .selected
            .saturating_add_signed(step)
            .min(last);
        self.reveal_palette_selection(tx);
    }

    fn reveal_palette_selection(&self, tx: &mut Tx) {
        let Some(browser) = self.browser() else {
            return;
        };
        let palette = &browser.palette;
        let Some(key) = palette.lines().into_iter().find_map(|line| match line {
            Line::Row {
                entry,
                top,
                position,
            } if position == palette.selected => Some(rows::row_key(entry, top)),
            _ => None,
        }) else {
            return;
        };
        tx.scroll_into_view(key);
    }

    fn activate_palette_selected(&mut self) {
        if let Some(entry) = self
            .browser()
            .and_then(|browser| browser.palette.selected_entry())
        {
            self.activate_palette_entry(entry);
        }
    }

    fn activate_palette_entry(&mut self, entry: Entry) {
        let prepared = {
            let Some(browser) = self.browser() else {
                return;
            };
            let Results::Ready { found, .. } = &browser.palette.results else {
                return;
            };
            let ranked = &found.ranked;
            match entry {
                Entry::Song(index) => Prepared::Play(
                    ranked
                        .tracks
                        .iter()
                        .map(|ranked| ranked.item.clone())
                        .collect(),
                    index,
                ),
                Entry::Album(index) => {
                    let Some(album) = ranked.albums.get(index) else {
                        return;
                    };
                    Prepared::Album(album.item.id.clone())
                }
                Entry::Artist(index) => {
                    let Some(artist) = ranked.artists.get(index) else {
                        return;
                    };
                    Prepared::Artist(artist.item.id.clone())
                }
                Entry::Lyrics(index) => {
                    let Some(found) = found.lyrics.get(index) else {
                        return;
                    };
                    Prepared::Lyrics(
                        Box::new(found.track.clone()),
                        found.first.unwrap_or_default(),
                    )
                }
            }
        };
        self.close_command_palette();
        match prepared {
            Prepared::Play(tracks, index) => self.play_tracks(tracks, index),
            Prepared::Album(id) => self.open_album(id),
            Prepared::Artist(id) => self.open_artist(id),
            Prepared::Lyrics(track, start) => self.play_tracks_at(vec![*track], 0, start),
        }
    }
}
