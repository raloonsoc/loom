use std::ops::Range;
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, ElementId, Entity, FontFeatures, InteractiveElement, IntoElement,
    ParentElement, Render, SharedString, StatefulInteractiveElement, Styled, Subscription,
    TestSupportExt, UniformListScrollHandle, Window, div, px, uniform_list,
};
use loom_domain::Track;

use super::album_detail::format_duration;
use super::player_bar::{NowPlaying, NowPlayingChanged, PlayerBar};
use super::playing_mark::render_playing_mark;
use crate::theme::palette;

const TABULAR_FIGURES: &str = "tnum";
const ROW_GROUP: &str = "track-table-row";

pub(super) const ROW_HEIGHT: f32 = 42.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_RADIUS: f32 = 8.0;
const NUMBER_WIDTH: f32 = 32.0;
const COLUMN_GAP: f32 = 16.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ALBUM_WIDTH_FRACTION: f32 = 0.3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum TableHeight {
    Fill,
    Content,
}

struct TableRow {
    number: SharedString,
    title: SharedString,
    artist: SharedString,
    album: SharedString,
    duration: SharedString,
}

impl TableRow {
    fn new(position: usize, track: &Track) -> Self {
        Self {
            number: (position + 1).to_string().into(),
            title: track.title.clone().into(),
            artist: track.artist.clone().unwrap_or_default().into(),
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
    now_playing: Option<NowPlaying>,
    pub(super) highlighted: Option<usize>,
    pub(super) scroll: UniformListScrollHandle,
    tabular: FontFeatures,
    _now_playing_changed: Option<Subscription>,
}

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
            now_playing,
            highlighted: None,
            scroll: UniformListScrollHandle::new(),
            tabular: FontFeatures(Arc::new(vec![(TABULAR_FIGURES.into(), 1)])),
            _now_playing_changed: now_playing_changed,
        }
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

    fn is_playing(&self, index: usize) -> bool {
        self.now_playing.as_ref().is_some_and(|now| {
            self.tracks
                .get(index)
                .is_some_and(|track| track.id == now.track)
        })
    }

    fn render_rows(&self, range: Range<usize>, cx: &Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| Some(self.render_row(index, self.rows.get(index)?, cx)))
            .collect()
    }

    fn render_row(&self, index: usize, row: &TableRow, cx: &Context<Self>) -> AnyElement {
        let playing = self.is_playing(index);
        let highlighted = self.highlighted == Some(index);
        div()
            .id(row_id(self.list_id, index))
            .test_support()
            .group(ROW_GROUP)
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
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .when(playing, |title| {
                                title.text_color(palette(cx).playing_accent)
                            })
                            .child(row.title.clone()),
                    )
                    .when(!row.artist.is_empty(), |cell| {
                        cell.child(
                            div()
                                .truncate()
                                .text_color(palette(cx).muted_text)
                                .child(row.artist.clone()),
                        )
                    }),
            )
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
            .into_any_element()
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
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(list.flex_1()),
            TableHeight::Content => div()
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
