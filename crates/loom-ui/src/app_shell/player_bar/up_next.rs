use std::ops::Range;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, ElementId, FontWeight, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    TestSupportExt, div, img, px, uniform_list,
};
use loom_domain::{Track, TrackId};

use super::PlayerBar;
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::playing_mark::render_playing_mark;
use crate::theme::palette;

const ROW_ID_PREFIX: &str = "up-next-row";
const LIST_ID: &str = "up-next-list";
const TAB_LABEL: &str = "Up next";
const NOW_PLAYING_HEADING: &str = "NOW PLAYING";
const NEXT_FROM_HEADING: &str = "NEXT FROM";
const NEXT_UP_HEADING: &str = "NEXT UP";
const EMPTY_LABEL: &str = "Nothing else is queued";

const PANEL_WIDTH: f32 = 460.0;
const PANEL_PADDING: f32 = 20.0;
const TAB_PADDING_X: f32 = 12.0;
const TAB_PADDING_Y: f32 = 6.0;
const TAB_STRIP_PADDING: f32 = 3.0;
const TAB_RADIUS: f32 = 8.0;
const TAB_TEXT_SIZE: f32 = 14.0;
const HEADING_TOP: f32 = 24.0;
const HEADING_BOTTOM: f32 = 8.0;
const HEADING_SIZE: f32 = 10.0;
const CARD_RADIUS: f32 = 10.0;
const CARD_BORDER_ALPHA: f32 = 0.4;
const ROW_HEIGHT: f32 = 50.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_GAP: f32 = 12.0;
const THUMB_SIZE: f32 = 34.0;
const THUMB_RADIUS: f32 = 6.0;
const TITLE_SIZE: f32 = 14.0;
const ARTIST_SIZE: f32 = 12.0;
const DURATION_SIZE: f32 = 13.0;

pub(super) fn up_next_row(index: usize) -> (&'static str, usize) {
    (ROW_ID_PREFIX, index)
}

impl PlayerBar {
    pub(super) fn render_up_next(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let count = self.upcoming.len();
        div()
            .w(px(PANEL_WIDTH))
            .flex_none()
            .h_full()
            .p(px(PANEL_PADDING))
            .flex()
            .flex_col()
            .border_l_1()
            .border_color(palette(cx).border)
            .bg(palette(cx).sheet_panel)
            .child(Self::render_tabs(cx))
            .child(Self::render_heading(NOW_PLAYING_HEADING.into(), cx))
            .when_some(self.current().cloned(), |panel, track| {
                panel.child(self.render_playing_card(&track, cx))
            })
            .child(Self::render_heading(self.up_next_heading(), cx))
            .map(|panel| {
                if count == 0 {
                    return panel.child(
                        div()
                            .px(px(ROW_PADDING_X))
                            .text_size(px(ARTIST_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(EMPTY_LABEL),
                    );
                }
                panel.child(
                    uniform_list(
                        LIST_ID,
                        count,
                        cx.processor(|bar, range, _window, cx| bar.render_up_next_rows(range, cx)),
                    )
                    .flex_1(),
                )
            })
    }

    fn up_next_heading(&self) -> SharedString {
        let album = self.current().and_then(|track| track.album_id.as_ref());
        let same_album = album.is_some()
            && self
                .upcoming
                .iter()
                .filter_map(|id| self.tracks.get(id))
                .all(|track| track.album_id.as_ref() == album);
        let name = self.current().and_then(|track| track.album.as_deref());
        match name {
            Some(name) if same_album => {
                format!("{NEXT_FROM_HEADING} {}", name.to_uppercase()).into()
            }
            Some(_) | None => NEXT_UP_HEADING.into(),
        }
    }

    fn render_tabs(cx: &App) -> impl IntoElement {
        div().flex().child(
            div()
                .p(px(TAB_STRIP_PADDING))
                .rounded(px(TAB_RADIUS))
                .bg(palette(cx).selected_background)
                .child(
                    div()
                        .px(px(TAB_PADDING_X))
                        .py(px(TAB_PADDING_Y))
                        .rounded(px(TAB_RADIUS))
                        .bg(palette(cx).raised_surface)
                        .text_size(px(TAB_TEXT_SIZE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(TAB_LABEL),
                ),
        )
    }

    fn render_heading(label: SharedString, cx: &App) -> impl IntoElement {
        div()
            .pt(px(HEADING_TOP))
            .pb(px(HEADING_BOTTOM))
            .px(px(ROW_PADDING_X))
            .text_size(px(HEADING_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette(cx).muted_text)
            .truncate()
            .child(label)
    }

    fn render_playing_card(&self, track: &Track, cx: &mut Context<Self>) -> impl IntoElement {
        let border = Rgba {
            a: CARD_BORDER_ALPHA,
            ..palette(cx).playing_accent
        };
        self.render_track_row(track, cx)
            .rounded(px(CARD_RADIUS))
            .border_1()
            .border_color(border)
            .bg(palette(cx).positive_surface)
            .child(render_playing_mark(self.state, cx))
    }

    fn render_up_next_rows(&self, range: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        range
            .filter_map(|index| {
                let id = self.upcoming.get(index)?;
                let track = self.tracks.get(id)?;
                Some(self.render_up_next_row(index, id.clone(), track, cx))
            })
            .collect()
    }

    fn render_up_next_row(
        &self,
        index: usize,
        id: TrackId,
        track: &Track,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let duration = track.duration.map(format_duration);
        let row = self
            .render_track_row(track, cx)
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .hover(|style| style.bg(palette(cx).hover_background))
            .when_some(duration, |row, duration| {
                row.child(
                    div()
                        .flex_none()
                        .text_size(px(DURATION_SIZE))
                        .text_color(palette(cx).muted_text)
                        .font_features(self.tabular.clone())
                        .child(duration),
                )
            });
        div()
            .id(ElementId::from(up_next_row(index)))
            .test_support()
            .on_click(cx.listener(move |bar, _, _, _| bar.jump_to(id.clone())))
            .child(row)
            .into_any_element()
    }

    fn render_track_row(&self, track: &Track, cx: &mut Context<Self>) -> gpui_kit::Div {
        let cover = track
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        div()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ROW_GAP))
            .child(
                div()
                    .size(px(THUMB_SIZE))
                    .flex_none()
                    .rounded(px(THUMB_RADIUS))
                    .overflow_hidden()
                    .bg(palette(cx).icon_surface)
                    .when_some(cover, |frame, cover| {
                        frame.child(
                            img(cover)
                                .size_full()
                                .rounded(px(THUMB_RADIUS))
                                .object_fit(ObjectFit::Cover),
                        )
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(SharedString::from(track.title.clone())),
                    )
                    .when_some(track.artist.clone(), |info, artist| {
                        info.child(
                            div()
                                .text_size(px(ARTIST_SIZE))
                                .text_color(palette(cx).muted_text)
                                .truncate()
                                .child(artist),
                        )
                    }),
            )
    }
}
