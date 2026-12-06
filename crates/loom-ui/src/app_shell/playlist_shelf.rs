use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, ElementId, Entity, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription, Task,
    TestSupportExt, Window, div, px,
};
use loom_domain::{Playlist, PlaylistId};

use super::album_tile::{TileShape, render_cover};
use super::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const SECTION_LABEL: &str = "Playlists";
const ENTRY_ID_PREFIX: &str = "sidebar-playlist";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";

const ENTRY_GAP: f32 = 2.0;
const ENTRY_PADDING_X: f32 = 8.0;
const ENTRY_PADDING_Y: f32 = 4.0;
const ENTRY_RADIUS: f32 = 8.0;
const THUMB_SIZE: f32 = 32.0;
const THUMB_GAP: f32 = 10.0;
const NAME_SIZE: f32 = 14.0;
const COUNT_SIZE: f32 = 12.0;
const SECTION_LABEL_SIZE: f32 = 12.0;
const SECTION_LABEL_GAP: f32 = 6.0;

pub(super) struct OpenPlaylist(pub(super) PlaylistId);

pub(super) fn entry_id(position: usize) -> ElementId {
    (ENTRY_ID_PREFIX, position).into()
}

struct ShelfEntry {
    playlist: Playlist,
    count: SharedString,
}

impl From<Playlist> for ShelfEntry {
    fn from(playlist: Playlist) -> Self {
        let noun = if playlist.track_count == 1 {
            SONG_SINGULAR
        } else {
            SONG_PLURAL
        };
        Self {
            count: format!("{} {noun}", playlist.track_count).into(),
            playlist,
        }
    }
}

pub(super) struct PlaylistShelf {
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    entries: Vec<ShelfEntry>,
    pub(super) selected: Option<PlaylistId>,
    loading: Option<Task<()>>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenPlaylist> for PlaylistShelf {}

impl PlaylistShelf {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Self {
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());
        let mut shelf = Self {
            library,
            covers,
            entries: Vec::new(),
            selected: None,
            loading: None,
            _covers_changed: covers_changed,
        };
        shelf.reload(cx);
        shelf
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |shelf, cx| {
            let result = cx
                .background_spawn(async move { library.playlists() })
                .await;
            let playlists = match result {
                Ok(playlists) => playlists,
                Err(error) => {
                    tracing::warn!(%error, "could not load the playlists");
                    return;
                }
            };
            if shelf
                .update(cx, |shelf, cx| {
                    shelf.entries = playlists.into_iter().map(ShelfEntry::from).collect();
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the playlist shelf closed before the playlists loaded");
            }
        }));
    }

    pub(super) fn select(&mut self, playlist: Option<PlaylistId>, cx: &mut Context<Self>) {
        self.selected = playlist;
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn names(&self) -> Vec<String> {
        self.entries
            .iter()
            .map(|entry| entry.playlist.name.clone())
            .collect()
    }

    fn render_entry(
        &self,
        position: usize,
        entry: &ShelfEntry,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let cover = entry
            .playlist
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let selected = self.selected.as_ref() == Some(&entry.playlist.id);
        let id = entry.playlist.id.clone();
        div()
            .id(entry_id(position))
            .test_support()
            .px(px(ENTRY_PADDING_X))
            .py(px(ENTRY_PADDING_Y))
            .flex()
            .items_center()
            .gap(px(THUMB_GAP))
            .rounded(px(ENTRY_RADIUS))
            .cursor_pointer()
            .when_else(
                selected,
                |entry| entry.bg(palette(cx).selected_background),
                |entry| entry.hover(|entry| entry.bg(palette(cx).hover_background)),
            )
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(OpenPlaylist(id.clone()))))
            .child(render_cover(
                cover,
                IconName::Playlist,
                px(THUMB_SIZE),
                TileShape::Square,
                cx,
            ))
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(NAME_SIZE))
                            .truncate()
                            .child(entry.playlist.name.clone()),
                    )
                    .child(
                        div()
                            .text_size(px(COUNT_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(entry.count.clone()),
                    ),
            )
    }
}

impl Render for PlaylistShelf {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entries = self
            .entries
            .iter()
            .enumerate()
            .map(|(position, entry)| self.render_entry(position, entry, cx))
            .collect::<Vec<_>>();
        div()
            .flex()
            .flex_col()
            .gap(px(ENTRY_GAP))
            .child(
                div()
                    .px(px(ENTRY_PADDING_X))
                    .pb(px(SECTION_LABEL_GAP))
                    .text_size(px(SECTION_LABEL_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(SECTION_LABEL),
            )
            .children(entries)
    }
}
