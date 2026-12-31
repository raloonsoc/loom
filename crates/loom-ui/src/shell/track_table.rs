mod drag;
mod row_view;

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use loom_domain::{PlaybackState, PlaylistId, Track, TrackId};
use rune::{Cx, El, GrowthSpec, ScrollSpec, Tx, col};

use super::page_scroll::PageScroll;
use super::row_drag::is_move;
use super::{MenuTarget, PlaylistEntry, Shell};
use crate::ActiveTheme;
use crate::CoverArea;
use crate::visual::fade_edges;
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RowWidth {
    Wide,
    Narrow,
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
    most_rows: usize,
    tracks: Arc<[Track]>,
    revision: u64,
    row_revisions: Arc<[u64]>,
    on_edit: Option<Edit>,
    now_playing: Option<(TrackId, PlaybackState)>,
    visible_rows: Rc<RefCell<Range<usize>>>,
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
            most_rows: usize::MAX,
            tracks: Arc::from([]),
            revision: 0,
            row_revisions: Arc::from([]),
            on_edit: None,
            now_playing: None,
            visible_rows: Rc::default(),
        }
    }

    #[must_use]
    pub fn with_covers(mut self) -> Self {
        self.covers = true;
        self
    }

    pub(super) fn show_at_most(&mut self, rows: usize) {
        self.most_rows = rows;
        self.revision = self.revision.wrapping_add(1);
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
    }

    #[must_use]
    pub fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.now_playing = now_playing;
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
    pub(super) fn render_rows(&self, cx: &Cx<Shell>, theme: &ActiveTheme, width: RowWidth) -> El {
        self.render_table(cx, theme, None, width)
    }

    #[must_use]
    pub(super) fn render_with_scroll(
        &self,
        cx: &Cx<Shell>,
        theme: &ActiveTheme,
        scroll: Option<&PageScroll>,
    ) -> El {
        self.render_table(cx, theme, scroll, RowWidth::Wide)
    }

    fn render_table(
        &self,
        cx: &Cx<Shell>,
        theme: &ActiveTheme,
        scroll: Option<&PageScroll>,
        width: RowWidth,
    ) -> El {
        let id = self.id;
        let len = self.tracks.len().min(self.most_rows);
        let playlist_edit = match self.editing {
            RowEditing::Locked => None,
            RowEditing::Playlist(_) => self.on_edit,
        };
        let animated_track = self
            .now_playing
            .as_ref()
            .filter(|(_, state)| {
                *state == PlaybackState::Playing && cx.window_focused() && !cx.is_reduced_motion()
            })
            .map(|(track, _)| track.clone());
        let playing = self.now_playing.as_ref().map(|(track, state)| {
            let state = if animated_track.is_some()
                && !visible_track(&self.tracks, &self.visible_rows.borrow(), track)
            {
                PlaybackState::Paused
            } else {
                *state
            };
            (track.clone(), playing_heights(state, cx))
        });
        let rows = Rows {
            id,
            tracks: Arc::clone(&self.tracks),
            editing: self.editing.clone(),
            playlist_edit,
            covers: self.covers,
            width,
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
        let list = self.track_visible_rows(list, animated_track, area);
        let table = col()
            .key(id)
            .w_full()
            .min_h(0.0)
            .growth(GrowthSpec::default())
            .child(list);
        match self.height {
            TableHeight::Fill => {
                let viewport = fade_edges(
                    &theme.palette,
                    col()
                        .w_full()
                        .grow(1.0)
                        .min_h(0.0)
                        .scroll(ScrollSpec::default())
                        .no_scroll_anchor()
                        .child(table),
                );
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

    fn track_visible_rows(&self, list: El, animated_track: Option<TrackId>, area: CoverArea) -> El {
        let tracks = Arc::clone(&self.tracks);
        let visible_rows = Rc::clone(&self.visible_rows);
        let covers = self.covers;
        list.on_visible_rows(move |shell: &mut Shell, visible: Range<usize>| {
            let previous = visible_rows.replace(visible.clone());
            let animate = animated_track.as_ref().is_some_and(|track| {
                visible_track(&tracks, &previous, track) != visible_track(&tracks, &visible, track)
            });
            if covers && let Some(browser) = shell.browser_mut() {
                let covers = tracks
                    .get(visible)
                    .into_iter()
                    .flatten()
                    .filter_map(|track| track.cover_art.clone())
                    .collect();
                browser.covers.show(area, covers);
            }
            animate
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if covers && let Some(browser) = shell.browser_mut() {
                browser.covers.hide(area);
            }
        })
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
    is_move(from, to, count).then_some(TableEdit::Move { from, to })
}

fn visible_track(tracks: &[Track], rows: &Range<usize>, playing: &TrackId) -> bool {
    tracks[rows.start.min(tracks.len())..rows.end.min(tracks.len())]
        .iter()
        .any(|track| &track.id == playing)
}
