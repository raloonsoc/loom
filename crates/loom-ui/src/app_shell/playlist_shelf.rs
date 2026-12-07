use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{Icon, Sizable};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AppContext, Context, ElementId, Entity, EventEmitter, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription,
    TestSupportExt, Window, div, px,
};
use loom_domain::{Playlist, PlaylistId};

use super::album_tile::{TileShape, render_cover};
use super::cover_cache::CoverCache;
use super::custom_covers::CustomCovers;
use super::playlists::Playlists;
use crate::assets::IconName;
use crate::theme::palette;

const SECTION_LABEL: &str = "Playlists";
const ENTRY_ID_PREFIX: &str = "sidebar-playlist";
pub(super) const NEW_PLAYLIST_ID: &str = "sidebar-new-playlist";
pub(super) const NEW_PLAYLIST_NAME_ID: &str = "sidebar-new-playlist-name";
const NEW_PLAYLIST_PLACEHOLDER: &str = "Playlist name";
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

impl From<&Playlist> for ShelfEntry {
    fn from(playlist: &Playlist) -> Self {
        let noun = if playlist.track_count == 1 {
            SONG_SINGULAR
        } else {
            SONG_PLURAL
        };
        Self {
            count: format!("{} {noun}", playlist.track_count).into(),
            playlist: playlist.clone(),
        }
    }
}

pub(super) struct PlaylistShelf {
    playlists: Entity<Playlists>,
    covers: Entity<CoverCache>,
    custom_covers: Option<(Entity<CustomCovers>, Subscription)>,
    entries: Vec<ShelfEntry>,
    pub(super) selected: Option<PlaylistId>,
    new_name: Entity<InputState>,
    naming: bool,
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<OpenPlaylist> for PlaylistShelf {}

impl PlaylistShelf {
    pub(super) fn new(
        playlists: Entity<Playlists>,
        covers: Entity<CoverCache>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let new_name =
            cx.new(|cx| InputState::new(window, cx).placeholder(NEW_PLAYLIST_PLACEHOLDER));
        let subscriptions = [
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&playlists, |shelf, playlists, cx| {
                shelf.entries = playlists
                    .read(cx)
                    .entries
                    .iter()
                    .map(ShelfEntry::from)
                    .collect();
                cx.notify();
            }),
            cx.subscribe_in(
                &new_name,
                window,
                |shelf, _, event: &InputEvent, window, cx| match event {
                    InputEvent::PressEnter { .. } => shelf.create(window, cx),
                    InputEvent::Blur => shelf.stop_naming(window, cx),
                    InputEvent::Change | InputEvent::Focus => {}
                },
            ),
        ];

        Self {
            playlists,
            covers,
            custom_covers: None,
            entries: Vec::new(),
            selected: None,
            new_name,
            naming: false,
            _subscriptions: subscriptions,
        }
    }

    #[must_use]
    pub(super) fn with_custom_covers(
        mut self,
        custom_covers: Entity<CustomCovers>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = cx.observe(&custom_covers, |_, _, cx| cx.notify());
        self.custom_covers = Some((custom_covers, changed));
        self
    }

    pub(super) fn select(&mut self, playlist: Option<PlaylistId>, cx: &mut Context<Self>) {
        self.selected = playlist;
        cx.notify();
    }

    fn start_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = true;
        self.new_name
            .update(cx, |input, cx| input.focus(window, cx));
        cx.notify();
    }

    fn stop_naming(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.naming = false;
        self.new_name
            .update(cx, |input, cx| input.set_value("", window, cx));
        cx.notify();
    }

    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_name.read(cx).value().trim().to_owned();
        self.stop_naming(window, cx);
        if name.is_empty() {
            return;
        }
        self.playlists
            .update(cx, |playlists, cx| playlists.create(name, cx));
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
        let custom = self.custom_covers.as_ref().and_then(|(custom, _)| {
            custom.update(cx, |custom, cx| custom.cover(&entry.playlist.id, cx))
        });
        let cover = custom.or_else(|| {
            entry
                .playlist
                .cover_art
                .as_ref()
                .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)))
        });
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

    fn render_header(cx: &Context<Self>) -> impl IntoElement {
        div()
            .pl(px(ENTRY_PADDING_X))
            .pb(px(SECTION_LABEL_GAP))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .text_size(px(SECTION_LABEL_SIZE))
                    .text_color(palette(cx).muted_text)
                    .child(SECTION_LABEL),
            )
            .child(
                Button::new(NEW_PLAYLIST_ID)
                    .ghost()
                    .xsmall()
                    .icon(Icon::empty().path(IconName::Add.path()))
                    .on_click(cx.listener(|shelf, _, window, cx| shelf.start_naming(window, cx))),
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
            .child(Self::render_header(cx))
            .when(self.naming, |shelf| {
                shelf.child(
                    Input::new(&self.new_name)
                        .id(NEW_PLAYLIST_NAME_ID)
                        .aria_label(NEW_PLAYLIST_PLACEHOLDER),
                )
            })
            .children(entries)
    }
}
