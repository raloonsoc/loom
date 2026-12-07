use std::ops::Range;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, EventEmitter, FontFeatures,
    InteractiveElement, IntoElement, MouseButton, MouseDownEvent, ParentElement, Pixels, Point,
    Render, SharedString, StatefulInteractiveElement, Styled, Subscription, TestSupportExt,
    UniformListScrollHandle, Window, div, px, svg, uniform_list,
};
use loom_domain::{CoverArtId, PlaylistId, Track};

use super::action_menu::{ActionMenu, MenuTarget, PlaylistEntry};
use super::album_detail::format_duration;
use super::album_tile::{OpenArtist, TileShape, render_cover};
use super::artist_links::render_artist_links;
use super::cover_cache::CoverCache;
use super::player_bar::{NowPlaying, NowPlayingChanged, PlayerBar};
use super::playing_mark::render_playing_mark;
use crate::assets::IconName;
use crate::theme::palette;

const TABULAR_FIGURES: &str = "tnum";
const ROW_GROUP: &str = "track-table-row";
pub(super) const ARTIST_LINK_ID: &str = "track-artist-link";

pub(super) const ROW_HEIGHT: f32 = 56.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_RADIUS: f32 = 8.0;
const NUMBER_WIDTH: f32 = 32.0;
const COLUMN_GAP: f32 = 16.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ALBUM_WIDTH_FRACTION: f32 = 0.3;
pub(super) const MORE_BUTTON_ID: &str = "track-more";
const MORE_SIZE: f32 = 28.0;
const MORE_ICON_SIZE: f32 = 16.0;
const MORE_RADIUS: f32 = 6.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;
const DRAG_PREVIEW_PADDING: f32 = 8.0;
const COVER_SIZE: f32 = 40.0;
const TITLE_GAP: f32 = 12.0;
const TEXT_LINE_GAP: f32 = 2.0;
const DETAIL_TEXT_SIZE: f32 = 13.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableEdit {
    Remove(usize),
    Move { from: usize, to: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum RowEditing {
    Locked,
    Playlist(PlaylistId),
}

#[derive(Clone)]
struct DraggedRow {
    list_id: &'static str,
    index: usize,
    title: SharedString,
}

impl Render for DraggedRow {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .p(px(DRAG_PREVIEW_PADDING))
            .rounded(px(ROW_RADIUS))
            .text_size(px(ROW_TEXT_SIZE))
            .bg(palette(cx).raised_surface)
            .border_1()
            .border_color(palette(cx).border)
            .child(self.title.clone())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableHeight {
    Fill,
    Content,
}

struct TableRow {
    cover_art: Option<CoverArtId>,
    number: SharedString,
    title: SharedString,
    album: SharedString,
    duration: SharedString,
}

impl TableRow {
    fn new(position: usize, track: &Track) -> Self {
        Self {
            cover_art: track.cover_art.clone(),
            number: (position + 1).to_string().into(),
            title: track.title.clone().into(),
            album: track.album.clone().unwrap_or_default().into(),
            duration: track
                .duration
                .map_or_else(String::new, format_duration)
                .into(),
        }
    }
}

pub(super) struct TrackTable {
    list_id: &'static str,
    height: TableHeight,
    tracks: Vec<Track>,
    rows: Vec<TableRow>,
    player: Option<Entity<PlayerBar>>,
    menu: Option<Entity<ActionMenu>>,
    covers: Option<(Entity<CoverCache>, Subscription)>,
    editing: RowEditing,
    now_playing: Option<NowPlaying>,
    pub(super) highlighted: Option<usize>,
    pub(super) scroll: UniformListScrollHandle,
    tabular: FontFeatures,
    _now_playing_changed: Option<Subscription>,
}

impl EventEmitter<TableEdit> for TrackTable {}

impl EventEmitter<OpenArtist> for TrackTable {}

pub(super) fn row_id(list_id: &'static str, position: usize) -> ElementId {
    (list_id, position).into()
}

impl TrackTable {
    pub(super) fn new(
        list_id: &'static str,
        height: TableHeight,
        player: Option<Entity<PlayerBar>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let now_playing_changed = player.as_ref().map(|player| {
            cx.subscribe(player, |table, _, NowPlayingChanged(now), cx| {
                table.now_playing.clone_from(now);
                cx.notify();
            })
        });
        let now_playing = player
            .as_ref()
            .and_then(|player| player.read(cx).now_playing());

        Self {
            list_id,
            height,
            tracks: Vec::new(),
            rows: Vec::new(),
            player,
            menu: None,
            covers: None,
            editing: RowEditing::Locked,
            now_playing,
            highlighted: None,
            scroll: UniformListScrollHandle::new(),
            tabular: FontFeatures(Arc::new(vec![(TABULAR_FIGURES.into(), 1)])),
            _now_playing_changed: now_playing_changed,
        }
    }

    #[must_use]
    pub(super) fn with_menu(mut self, menu: Entity<ActionMenu>, editing: RowEditing) -> Self {
        self.menu = Some(menu);
        self.editing = editing;
        self
    }

    #[must_use]
    pub(super) fn with_covers(
        mut self,
        covers: Entity<CoverCache>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = cx.observe(&covers, |_, _, cx| cx.notify());
        self.covers = Some((covers, changed));
        self
    }

    pub(super) fn tracks(&self) -> &[Track] {
        &self.tracks
    }

    pub(super) fn set_tracks(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        self.rows = tracks
            .iter()
            .enumerate()
            .map(|(position, track)| TableRow::new(position, track))
            .collect();
        self.tracks = tracks;
        self.highlighted = None;
        cx.notify();
    }

    pub(super) fn play_from(&self, index: usize, cx: &mut Context<Self>) {
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        if index >= self.tracks.len() {
            return;
        }
        let tracks = self.tracks.clone();
        player.update(cx, |player, _| player.play(tracks, index));
    }

    pub(super) fn shuffle(&self, cx: &mut Context<Self>) {
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        let tracks = self.tracks.clone();
        player.update(cx, |player, cx| player.play_shuffled(tracks, cx));
    }

    pub(super) fn move_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(last) = self.tracks.len().checked_sub(1) else {
            return;
        };
        let next = match self.highlighted {
            None => 0,
            Some(current) => current.saturating_add_signed(step).min(last),
        };
        self.highlighted = Some(next);
        self.scroll
            .scroll_to_item(next, gpui_kit::ScrollStrategy::Nearest);
        cx.notify();
    }

    pub(super) fn play_highlighted(&self, cx: &mut Context<Self>) {
        self.play_from(self.highlighted.unwrap_or_default(), cx);
    }

    pub(super) fn move_row(&self, from: usize, to: usize, cx: &mut Context<Self>) {
        if self.editing != RowEditing::Locked && from != to && to < self.tracks.len() {
            cx.emit(TableEdit::Move { from, to });
        }
    }

    fn open_menu(
        &self,
        index: usize,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(menu), Some(track)) = (&self.menu, self.tracks.get(index)) else {
            return;
        };
        let entry = match &self.editing {
            RowEditing::Playlist(playlist) => Some(PlaylistEntry {
                playlist: playlist.clone(),
                index,
            }),
            RowEditing::Locked => None,
        };
        let target = MenuTarget::Track {
            track: Box::new(track.clone()),
            entry,
        };
        menu.update(cx, |menu, cx| menu.open(target, position, window, cx));
    }

    fn is_playing(&self, index: usize) -> bool {
        self.now_playing.as_ref().is_some_and(|now| {
            self.tracks
                .get(index)
                .is_some_and(|track| track.id == now.track)
        })
    }

    fn render_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| {
                let row = self.rows.get(index)?;
                let track = self.tracks.get(index)?;
                Some(self.render_row(index, row, track, cx))
            })
            .collect()
    }

    fn render_title(
        &self,
        row: &TableRow,
        track: &Track,
        playing: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let cover = match (&self.covers, &row.cover_art) {
            (Some((covers, _)), Some(id)) => covers.update(cx, |covers, cx| covers.cover(id, cx)),
            _ => None,
        };
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(TITLE_GAP))
            .when(self.covers.is_some(), |cell| {
                cell.child(render_cover(
                    cover,
                    IconName::MusicNote,
                    px(COVER_SIZE),
                    TileShape::Square,
                    cx,
                ))
            })
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(TEXT_LINE_GAP))
                    .child(
                        div()
                            .truncate()
                            .when(playing, |title| {
                                title.text_color(palette(cx).playing_accent)
                            })
                            .child(row.title.clone()),
                    )
                    .when(track.artists.display.is_some(), |cell| {
                        cell.child(
                            render_artist_links(ARTIST_LINK_ID, &track.artists, cx)
                                .text_size(px(DETAIL_TEXT_SIZE))
                                .text_color(palette(cx).muted_text),
                        )
                    }),
            )
            .into_any_element()
    }

    fn render_row(
        &self,
        index: usize,
        row: &TableRow,
        track: &Track,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let playing = self.is_playing(index);
        let title = self.render_title(row, track, playing, cx);
        let highlighted = self.highlighted == Some(index);
        div()
            .id(row_id(self.list_id, index))
            .test_support()
            .group(ROW_GROUP)
            .w_full()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(COLUMN_GAP))
            .rounded(px(ROW_RADIUS))
            .text_size(px(ROW_TEXT_SIZE))
            .cursor_pointer()
            .map(|element| {
                if playing {
                    element.bg(palette(cx).positive_surface)
                } else if highlighted {
                    element.bg(palette(cx).selected_background)
                } else {
                    element.hover(|style| style.bg(palette(cx).hover_background))
                }
            })
            .on_click(cx.listener(move |table, _, _, cx| table.play_from(index, cx)))
            .child(self.render_number(row, playing, cx))
            .child(title)
            .child(
                div()
                    .w(gpui_kit::relative(ALBUM_WIDTH_FRACTION))
                    .min_w_0()
                    .truncate()
                    .text_color(palette(cx).muted_text)
                    .child(row.album.clone()),
            )
            .child(
                div()
                    .flex_none()
                    .text_color(palette(cx).muted_text)
                    .font_features(self.tabular.clone())
                    .child(row.duration.clone()),
            )
            .when(self.menu.is_some(), |element| {
                element.child(Self::render_more(index, cx)).on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |table, event: &MouseDownEvent, window, cx| {
                        table.open_menu(index, event.position, window, cx);
                    }),
                )
            })
            .map(|element| self.make_draggable(element, index, row, cx))
            .into_any_element()
    }

    fn make_draggable<E: StatefulInteractiveElement>(
        &self,
        element: E,
        index: usize,
        row: &TableRow,
        cx: &Context<Self>,
    ) -> E {
        if self.editing == RowEditing::Locked {
            return element;
        }
        let list_id = self.list_id;
        element
            .on_drag(
                DraggedRow {
                    list_id,
                    index,
                    title: row.title.clone(),
                },
                |row, _, _, cx| cx.new(|_| row.clone()),
            )
            .drag_over::<DraggedRow>(|style, _, _, cx| style.bg(palette(cx).selected_background))
            .on_drop(cx.listener(move |table, dragged: &DraggedRow, _, cx| {
                if dragged.list_id == list_id {
                    table.move_row(dragged.index, index, cx);
                }
            }))
    }

    fn render_more(index: usize, cx: &Context<Self>) -> impl IntoElement {
        div()
            .id(MORE_BUTTON_ID)
            .test_support()
            .size(px(MORE_SIZE))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(MORE_RADIUS))
            .opacity(HIDDEN)
            .group_hover(ROW_GROUP, |style| style.opacity(SHOWN))
            .hover(|style| style.bg(palette(cx).hover_background))
            .on_click(
                cx.listener(move |table, event: &gpui_kit::ClickEvent, window, cx| {
                    cx.stop_propagation();
                    table.open_menu(index, event.position(), window, cx);
                }),
            )
            .child(
                svg()
                    .path(IconName::More.path())
                    .size(px(MORE_ICON_SIZE))
                    .text_color(palette(cx).muted_text),
            )
    }

    fn render_number(&self, row: &TableRow, playing: bool, cx: &Context<Self>) -> AnyElement {
        let cell = div().w(px(NUMBER_WIDTH)).flex_none().flex().items_center();
        match self.now_playing.as_ref().filter(|_| playing) {
            Some(now) => cell.child(render_playing_mark(now.state, cx)),
            None => cell.child(
                div()
                    .text_color(palette(cx).muted_text)
                    .font_features(self.tabular.clone())
                    .child(row.number.clone()),
            ),
        }
        .into_any_element()
    }
}

impl Render for TrackTable {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let list = uniform_list(
            self.list_id,
            self.rows.len(),
            cx.processor(|table, range, _window, cx| table.render_rows(range, cx)),
        )
        .track_scroll(&self.scroll);
        match self.height {
            TableHeight::Fill => div()
                .w_full()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(list.flex_1()),
            TableHeight::Content => div()
                .w_full()
                .h(px(ROW_HEIGHT * row_count(self.rows.len())))
                .flex()
                .flex_col()
                .child(list.flex_1()),
        }
    }
}

fn row_count(rows: usize) -> f32 {
    u16::try_from(rows).map_or(f32::from(u16::MAX), f32::from)
}
