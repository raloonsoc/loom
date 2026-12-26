use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, BoxShadow, Context, Div, ElementId, FontWeight, Image, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    StyledImage, TestSupportExt, div, ease_out_quint, img, point, px, relative, svg,
};
use loom_domain::TrackId;

use super::stream_status::{SHEET_STREAM_STATUS_ID, StatusPlacement};
use super::view::{ControlSizes, render_round_button};
use super::{PlayerBar, Sheet, SheetChanged};

use crate::app_shell::entrance::{Rise, entrance};
use crate::app_shell::immersive::Immersion;

use crate::app_shell::album_detail::format_duration;
use crate::app_shell::line_slider::render_line;
use crate::app_shell::marquee::render_marquee;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const SHEET_ID: &str = "now-playing-sheet";
pub(in crate::app_shell) const COLLAPSE_ID: &str = "now-playing-collapse";
pub(in crate::app_shell) const NOW_PLAYING_LABEL: &str = "Now playing";
pub(in crate::app_shell) const SHEET_SLIDE: Duration = Duration::from_millis(320);
pub(in crate::app_shell) const TRACK_REVEAL_ID: &str = "now-playing-track";
pub(in crate::app_shell) const TRACK_REVEAL: Duration = Duration::from_millis(420);
const TRACK_RISE: Rise = Rise {
    duration: TRACK_REVEAL,
    distance: 12.0,
};
const ARTIST_SEPARATOR: &str = " · ";
const REMAINING_PREFIX: &str = "-";
const SHEET_TITLE_MARQUEE_ID: &str = "now-playing-title-marquee";
const SHEET_SUBTITLE_MARQUEE_ID: &str = "now-playing-subtitle-marquee";
const PLAYING_COLUMN_ID: &str = "now-playing-column";

const SHEET_CONTROLS: ControlSizes = ControlSizes {
    gap: 0.0,
    icon: 20.0,
    toggle: 56.0,
    toggle_icon: 20.0,
};
const COLUMN_WIDTH: f32 = 400.0;
const COLUMN_PADDING_Y: f32 = 40.0;
const COVER_RADIUS: f32 = 20.0;
const COVER_SHADOW_OFFSET_Y: f32 = 24.0;
const COVER_SHADOW_BLUR: f32 = 48.0;
const PLACEHOLDER_ICON_SIZE: f32 = 64.0;
const TITLE_TOP: f32 = 32.0;
const TITLE_SIZE: f32 = 24.0;
const SUBTITLE_SIZE: f32 = 15.0;
const SUBTITLE_TOP: f32 = 2.0;
const BADGE_ROW_TOP: f32 = 10.0;
const BADGE_ROW_GAP: f32 = 8.0;
const PROGRESS_TOP: f32 = 24.0;
const TIME_SIZE: f32 = 11.0;
const CONTROLS_TOP: f32 = 24.0;
const CONTROLS_PADDING_X: f32 = 20.0;
const VOLUME_TOP: f32 = 28.0;
const VOLUME_GAP: f32 = 12.0;
const VOLUME_ICON_SIZE: f32 = 16.0;
const COLLAPSE_INSET: f32 = 16.0;
const COLLAPSE_SIZE: f32 = 32.0;
const COLLAPSE_ICON_SIZE: f32 = 18.0;

impl PlayerBar {
    pub(super) fn expand(&mut self, cx: &mut Context<Self>) {
        self.sheet_closing = None;
        self.refresh_outputs(cx);
        self.set_sheet(Sheet::Open, cx);
    }

    pub(in crate::app_shell) fn collapse(&mut self, cx: &mut Context<Self>) {
        if self.sheet != Sheet::Open {
            return;
        }
        self.set_sheet(Sheet::Closing, cx);
        let slide = if cx.reduce_motion() {
            Duration::ZERO
        } else {
            SHEET_SLIDE
        };
        self.sheet_closing = Some(cx.spawn(async move |bar, cx| {
            cx.background_executor().timer(slide).await;
            if bar
                .update(cx, |bar, cx| bar.set_sheet(Sheet::Closed, cx))
                .is_err()
            {
                tracing::debug!("the player bar closed before the sheet slid down");
            }
        }));
    }

    pub(super) fn set_sheet(&mut self, sheet: Sheet, cx: &mut Context<Self>) {
        if self.sheet == sheet {
            return;
        }
        self.sheet = sheet;
        self.sheet_from = self.immersion.shown;
        self.sheet_since = cx.background_executor().now();
        if sheet != Sheet::Open {
            self.close_output_menu(cx);
        }
        cx.emit(SheetChanged);
        cx.notify();
    }

    pub(in crate::app_shell) fn update_immersion(
        &mut self,
        window_active: bool,
        cx: &mut Context<Self>,
    ) -> Immersion {
        let now = cx.background_executor().now();
        self.follow_cover(now, cx);
        let progress = if cx.reduce_motion() {
            1.0
        } else {
            let elapsed = now.saturating_duration_since(self.sheet_since);
            (elapsed.as_secs_f32() / SHEET_SLIDE.as_secs_f32()).min(1.0)
        };
        let eased = ease_out_quint()(progress);
        let shown = match self.sheet {
            Sheet::Closed => 0.0,
            Sheet::Open => self.sheet_from + (1.0 - self.sheet_from) * eased,
            Sheet::Closing => self.sheet_from * (1.0 - eased),
        };
        let backdrop = self.backdrop.shade.is_some();
        let sliding = self.sheet != Sheet::Closed && progress < 1.0;
        let crossfading = backdrop && shown > 0.0 && self.backdrop.fading(now);
        self.immersion = Immersion {
            shown,
            backdrop,
            moving: sliding || crossfading,
        };
        self.keep_drifting(self.immersion.level(), window_active, now, cx);
        self.immersion
    }

    pub(super) fn render_sheet(&self, cx: &mut Context<Self>) -> AnyElement {
        let immersion = self.immersion;
        div()
            .id(SHEET_ID)
            .test_support()
            .block_mouse_except_scroll()
            .relative()
            .top(relative(1.0 - immersion.shown))
            .size_full()
            .flex()
            .map(|sheet| {
                if immersion.backdrop {
                    sheet.opacity(immersion.shown)
                } else {
                    sheet.bg(palette(cx).sheet_surface)
                }
            })
            .child(self.render_playing_column(immersion, cx))
            .child(self.render_side_panel(immersion, cx))
            .into_any_element()
    }

    fn render_playing_column(
        &self,
        immersion: Immersion,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let column = div()
            .id(PLAYING_COLUMN_ID)
            .test_support()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .child(Self::render_collapse(cx));
        let Some(track) = self.current().cloned() else {
            return column;
        };
        let cover = track
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        let format_badge = self.render_format_badge(&track, immersion, cx);
        let stream_status =
            self.render_stream_status(SHEET_STREAM_STATUS_ID, StatusPlacement::Sheet, cx);
        let badges = (format_badge.is_some() || stream_status.is_some()).then(|| {
            div()
                .pt(px(BADGE_ROW_TOP))
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(BADGE_ROW_GAP))
                .children(format_badge)
                .children(stream_status)
        });
        let subtitle = [track.artists.display.as_deref(), track.album.as_deref()]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(ARTIST_SEPARATOR);

        column.child(
            div()
                .min_h_full()
                .py(px(COLUMN_PADDING_Y))
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .w(px(COLUMN_WIDTH))
                        .max_w_full()
                        .flex()
                        .flex_col()
                        .child(Self::render_track_reveal(
                            &track.id,
                            div()
                                .child(Self::render_cover(cover, cx))
                                .child(div().pt(px(TITLE_TOP)).child(render_marquee(
                                    SHEET_TITLE_MARQUEE_ID,
                                    SharedString::from(track.title),
                                    px(TITLE_SIZE),
                                    FontWeight::BOLD,
                                    self.state,
                                )))
                                .child(
                                    div()
                                        .pt(px(SUBTITLE_TOP))
                                        .text_color(palette(cx).muted_text)
                                        .child(render_marquee(
                                            SHEET_SUBTITLE_MARQUEE_ID,
                                            SharedString::from(subtitle),
                                            px(SUBTITLE_SIZE),
                                            FontWeight::NORMAL,
                                            self.state,
                                        )),
                                ),
                            cx,
                        ))
                        .children(badges)
                        .child(self.render_sheet_progress(cx))
                        .child(
                            div()
                                .pt(px(CONTROLS_TOP))
                                .px(px(CONTROLS_PADDING_X))
                                .child(self.render_controls(SHEET_CONTROLS, cx)),
                        )
                        .child(self.render_sheet_volume(cx)),
                ),
        )
    }

    fn render_track_reveal(track: &TrackId, content: Div, cx: &Context<Self>) -> AnyElement {
        let content = content
            .id(TRACK_REVEAL_ID)
            .test_support()
            .relative()
            .flex()
            .flex_col();
        entrance(
            ElementId::Name(format!("{TRACK_REVEAL_ID}-{track}").into()),
            content,
            TRACK_RISE,
            Styled::top,
            cx,
        )
    }

    fn render_collapse(cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .top(px(COLLAPSE_INSET))
            .left(px(COLLAPSE_INSET))
            .child(
                render_round_button(
                    COLLAPSE_ID,
                    IconName::Collapse,
                    COLLAPSE_SIZE,
                    COLLAPSE_ICON_SIZE,
                    cx,
                )
                .on_click(cx.listener(|bar, _, _, cx| bar.collapse(cx)))
                .test_support(),
            )
    }

    fn render_cover(cover: Option<Arc<Image>>, cx: &Context<Self>) -> impl IntoElement {
        div()
            .w_full()
            .aspect_square()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(COVER_RADIUS))
            .overflow_hidden()
            .bg(palette(cx).icon_surface)
            .shadow(vec![BoxShadow {
                color: palette(cx).shadow.into(),
                offset: point(px(0.0), px(COVER_SHADOW_OFFSET_Y)),
                blur_radius: px(COVER_SHADOW_BLUR),
                spread_radius: px(0.0),
                inset: false,
            }])
            .map(|frame| match cover {
                Some(cover) => frame.child(
                    img(cover)
                        .size_full()
                        .rounded(px(COVER_RADIUS))
                        .object_fit(ObjectFit::Cover),
                ),
                None => frame.child(
                    svg()
                        .path(IconName::Album.path())
                        .size(px(PLACEHOLDER_ICON_SIZE))
                        .text_color(palette(cx).muted_text),
                ),
            })
    }

    fn render_sheet_progress(&self, cx: &Context<Self>) -> impl IntoElement {
        let remaining = self.duration().map_or_else(
            || self.total_label().to_string(),
            |duration| {
                format!(
                    "{REMAINING_PREFIX}{}",
                    format_duration(duration.saturating_sub(self.position))
                )
            },
        );
        div()
            .pt(px(PROGRESS_TOP))
            .flex()
            .flex_col()
            .child(
                div()
                    .id(super::PROGRESS_ID)
                    .test_support()
                    .w_full()
                    .child(render_line(&self.progress, self.duration().is_none(), cx)),
            )
            .child(
                div()
                    .flex()
                    .justify_between()
                    .text_size(px(TIME_SIZE))
                    .text_color(palette(cx).muted_text)
                    .font_features(self.tabular.clone())
                    .child(format_duration(self.position))
                    .child(remaining),
            )
    }

    fn render_sheet_volume(&self, cx: &Context<Self>) -> impl IntoElement {
        div()
            .pt(px(VOLUME_TOP))
            .flex()
            .items_center()
            .gap(px(VOLUME_GAP))
            .child(
                svg()
                    .path(IconName::Volume.path())
                    .size(px(VOLUME_ICON_SIZE))
                    .flex_none()
                    .text_color(palette(cx).muted_text),
            )
            .child(div().id(super::view::VOLUME_ID).flex_1().child(render_line(
                &self.volume,
                false,
                cx,
            )))
            .child(self.render_output_chip(cx))
    }
}

#[cfg(test)]
mod tests;
