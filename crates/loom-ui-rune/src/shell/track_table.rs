mod drag;
mod row_view;

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::ops::Range;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use loom_domain::{PlaybackState, PlaylistId, Track, TrackId};
use rune::{Cx, El, GrowthSpec, ScrollSpec, Tx, col};

use super::page_scroll::PageScroll;
use super::{MenuTarget, PlaylistEntry, Shell};
use crate::ActiveTheme;
use crate::CoverArea;
use crate::visual::playing_heights;

use row_view::Rows;

pub(super) const ROW_HEIGHT: f32 = 56.0;

static NEXT_TABLE: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableEdit {
    Remove(usize),
    Move { from: usize, to: usize },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableHeight {
    Fill,
    Content,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RowEditing {
    Locked,
    Playlist(PlaylistId),
}

type Edit = fn(&mut Shell, TableEdit, &mut Tx);

pub struct TrackTable {
    id: &'static str,
    instance: u64,
    height: TableHeight,
    editing: RowEditing,
    covers: bool,
    tracks: Arc<[Track]>,
    revision: u64,
    row_revisions: Arc<[u64]>,
    on_edit: Option<Edit>,
    now_playing: Option<(TrackId, PlaybackState)>,
    lists_playing_track: bool,
}

impl TrackTable {
    #[must_use]
    pub fn new(id: &'static str, height: TableHeight) -> Self {
        Self {
            id,
            instance: NEXT_TABLE.fetch_add(1, Ordering::Relaxed),
            height,
            editing: RowEditing::Locked,
            covers: false,
            tracks: Arc::from([]),
            revision: 0,
            row_revisions: Arc::from([]),
            on_edit: None,
            now_playing: None,
            lists_playing_track: false,
        }
    }

    #[must_use]
    pub fn with_covers(mut self) -> Self {
        self.covers = true;
        self
    }

    #[must_use]
    pub fn with_editing(mut self, editing: RowEditing, on_edit: Edit) -> Self {
        self.editing = editing;
        self.on_edit = Some(on_edit);
        self
    }

    pub fn set_tracks(&mut self, tracks: Vec<Track>) {
        self.revision = self.revision.wrapping_add(1);
        let revision = self.revision;
        let row_revisions = tracks
            .iter()
            .enumerate()
            .map(|(index, track)| {
                let unchanged = self.tracks.get(index) == Some(track);
                match self.row_revisions.get(index) {
                    Some(&previous) if unchanged => previous,
                    _ => revision,
                }
            })
            .collect();
        self.row_revisions = row_revisions;
        self.tracks = tracks.into();
        self.find_playing_track();
    }

    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.now_playing = now_playing;
        self.find_playing_track();
    }

    fn find_playing_track(&mut self) {
        self.lists_playing_track = self
            .now_playing
            .as_ref()
            .is_some_and(|(playing, _)| self.tracks.iter().any(|track| &track.id == playing));
    }

    #[must_use]
    pub(super) fn cover_area(&self) -> CoverArea {
        CoverArea::owned(self.id, self.instance)
    }

    #[must_use]
    pub(in crate::shell) fn is_empty(&self) -> bool {
        self.tracks.is_empty()
    }

    pub fn play_from(&self, shell: &mut Shell, index: usize) {
        if index < self.tracks.len() {
            shell.play_tracks(self.tracks.to_vec(), index);
        }
    }

    #[must_use]
    pub fn render(&self, cx: &Cx<Shell>, theme: &ActiveTheme) -> El {
        self.render_with_scroll(cx, theme, None)
    }

    #[must_use]
    pub(super) fn render_with_scroll(
        &self,
        cx: &Cx<Shell>,
        theme: &ActiveTheme,
        scroll: Option<&PageScroll>,
    ) -> El {
        let id = self.id;
        let len = self.tracks.len();
        let playlist_edit = match self.editing {
            RowEditing::Locked => None,
            RowEditing::Playlist(_) => self.on_edit,
        };
        let playing = self
            .now_playing
            .as_ref()
            .filter(|_| self.lists_playing_track)
            .map(|(track, state)| (track.clone(), playing_heights(*state, cx)));
        let rows = Rows {
            id,
            tracks: Arc::clone(&self.tracks),
            editing: self.editing.clone(),
            playlist_edit,
            covers: self.covers,
            playing,
            palette: theme.palette,
            scale: cx.env().scale,
        };
        let editable = playlist_edit.is_some();
        let revisions = Arc::clone(&self.row_revisions);
        let revision = self.revision;
        let area = self.cover_area();
        let list = col()
            .key(format!("{id}-table-{}", self.instance))
            .w_full()
            .min_h(0.0)
            .growth(GrowthSpec::default())
            .virtual_rows::<Shell>(
                len,
                ROW_HEIGHT,
                move |_, index| {
                    let row_revision = revisions.get(index).copied().unwrap_or_default();
                    Cow::Owned(format!("{id}-{index}-{row_revision}"))
                },
                move |shell, index| rows.render(shell, index),
            )
            .virtual_rows_version(revision)
            .no_scroll_anchor();
        let list = if self.covers {
            let tracks = Arc::clone(&self.tracks);
            list.on_visible_rows(move |shell: &mut Shell, visible: Range<usize>| {
                let covers = tracks
                    .get(visible)
                    .into_iter()
                    .flatten()
                    .filter_map(|track| track.cover_art.clone())
                    .collect();
                if let Some(browser) = shell.browser_mut() {
                    browser.covers.show(area, covers);
                }
                false
            })
            .on_unmount(move |shell: &mut Shell, _| {
                if let Some(browser) = shell.browser_mut() {
                    browser.covers.hide(area);
                }
            })
        } else {
            list
        };
        let table = col()
            .key(id)
            .w_full()
            .min_h(0.0)
            .growth(GrowthSpec::default())
            .child(list);
        match self.height {
            TableHeight::Fill => {
                let viewport = col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .no_scroll_anchor()
                    .child(table);
                let viewport = if editable {
                    viewport.scroll_drag_auto_scroll(rune::DragAutoScroll::default())
                } else {
                    viewport
                };
                match scroll {
                    Some(scroll) => scroll.attach(viewport),
                    None => viewport,
                }
            }
            TableHeight::Content => {
                let rows = f32::from(u16::try_from(len).unwrap_or(u16::MAX));
                table.h(ROW_HEIGHT * rows).shrink_by(0.0)
            }
        }
    }
}

fn menu_target(track: &Track, editing: &RowEditing, index: usize) -> MenuTarget {
    let entry = match editing {
        RowEditing::Locked => None,
        RowEditing::Playlist(playlist) => Some(PlaylistEntry {
            playlist: playlist.clone(),
            index,
        }),
    };
    MenuTarget::Track {
        track: Box::new(track.clone()),
        entry,
    }
}

fn move_edit(from: usize, to: usize, count: usize) -> Option<TableEdit> {
    (from != to && from < count && to < count).then_some(TableEdit::Move { from, to })
}
