use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, BoxShadow, Context, FontWeight, Hsla, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Render, Rgba, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    TestSupportExt, Window, div, img, linear_color_stop, linear_gradient, point, px, svg,
};
use loom_audio::Command;
use loom_domain::{PlaybackState, RepeatMode, ShuffleMode, Track};

use super::{
    EXPAND_ID, NEXT_ID, PREVIOUS_ID, PROGRESS_ID, PlayerBar, REPEAT_ID, SHUFFLE_ID, Sheet,
    TOGGLE_ID,
};
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::line_slider::render_line;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const BAR_ID: &str = "player-bar";
pub(super) const VOLUME_ID: &str = "player-volume";
pub(super) const UNKNOWN_TIME: &str = "–:––";

const GLASS_ANGLE: f32 = 180.0;
const HOVER_OPACITY: f32 = 0.6;

const BAR_HEIGHT: f32 = 60.0;
const BAR_RADIUS: f32 = 16.0;
const BAR_PADDING_LEFT: f32 = 8.0;
const BAR_PADDING_RIGHT: f32 = 12.0;
const BAR_GAP: f32 = 20.0;
const SHADOW_OFFSET_Y: f32 = 16.0;
const SHADOW_BLUR: f32 = 44.0;
const SHADOW_NEAR_OFFSET_Y: f32 = 2.0;
const SHADOW_NEAR_BLUR: f32 = 6.0;
const HIGHLIGHT_OFFSET_Y: f32 = 1.0;
const HIGHLIGHT_SPREAD: f32 = 0.5;
const COVER_SIZE: f32 = 44.0;
const COVER_RADIUS: f32 = 8.0;
const TRACK_WIDTH: f32 = 200.0;
const TRACK_GAP: f32 = 14.0;
const TITLE_SIZE: f32 = 14.0;
const ARTIST_SIZE: f32 = 12.0;
const CONTROL_ICON_SIZE: f32 = 15.0;
const BAR_CONTROLS: ControlSizes = ControlSizes {
    gap: 15.0,
    icon: CONTROL_ICON_SIZE,
    toggle: 34.0,
    toggle_icon: 13.0,
};
const EXPAND_SIZE: f32 = 28.0;
const TIME_SIZE: f32 = 11.0;
const TIME_WIDTH: f32 = 34.0;
const PROGRESS_GAP: f32 = 8.0;
const VOLUME_WIDTH: f32 = 64.0;
const VOLUME_GAP: f32 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct ControlSizes {
    pub(super) gap: f32,
    pub(super) icon: f32,
    pub(super) toggle: f32,
    pub(super) toggle_icon: f32,
}

pub(super) fn render_round_button(
    id: &'static str,
    icon: IconName,
    size: f32,
    icon_size: f32,
    cx: &App,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    div()
        .id(id)
        .size(px(size))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .cursor_pointer()
        .hover(|style| style.bg(palette(cx).hover_background))
        .child(
            svg()
                .path(icon.path())
                .size(px(icon_size))
                .text_color(palette(cx).text),
        )
}

impl PlayerBar {
    fn render_track(&self, track: &Track, cx: &mut Context<Self>) -> impl IntoElement {
        let cover = track
            .cover_art
            .as_ref()
            .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
        div()
            .w(px(TRACK_WIDTH))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(TRACK_GAP))
            .child(
                div()
                    .size(px(COVER_SIZE))
                    .flex_none()
                    .rounded(px(COVER_RADIUS))
                    .overflow_hidden()
                    .bg(palette(cx).icon_surface)
                    .when_some(cover, |frame, cover| {
                        frame.child(
                            img(cover)
                                .size_full()
                                .rounded(px(COVER_RADIUS))
                                .object_fit(ObjectFit::Cover),
                        )
                    }),
            )
            .child(
                div()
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

    pub(super) fn render_controls(
        &self,
        sizes: ControlSizes,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let toggle_icon = match self.state {
            PlaybackState::Playing | PlaybackState::Loading => IconName::Pause,
            PlaybackState::Paused | PlaybackState::Stopped => IconName::Play,
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(sizes.gap))
            .child(
                Self::render_control(
                    SHUFFLE_ID,
                    IconName::Shuffle,
                    sizes.icon,
                    mode_color(self.shuffle == ShuffleMode::On, cx),
                )
                .on_click(cx.listener(|bar, _, _, cx| bar.toggle_shuffle(cx)))
                .test_support(),
            )
            .child(
                Self::render_control(
                    PREVIOUS_ID,
                    IconName::Previous,
                    sizes.icon,
                    palette(cx).text,
                )
                .on_click(cx.listener(|bar, _, _, _| bar.send(Command::Previous)))
                .test_support(),
            )
            .child(
                div()
                    .id(TOGGLE_ID)
                    .test_support()
                    .size(px(sizes.toggle))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(palette(cx).accent)
                    .on_click(cx.listener(|bar, _, _, _| bar.toggle()))
                    .child(
                        svg()
                            .path(toggle_icon.path())
                            .size(px(sizes.toggle_icon))
                            .text_color(palette(cx).on_accent),
                    ),
            )
            .child(
                Self::render_control(NEXT_ID, IconName::Next, sizes.icon, palette(cx).text)
                    .on_click(cx.listener(|bar, _, _, _| bar.send(Command::Next)))
                    .test_support(),
            )
            .child(
                Self::render_control(
                    REPEAT_ID,
                    IconName::Repeat,
                    sizes.icon,
                    mode_color(self.repeat != RepeatMode::Off, cx),
                )
                .on_click(cx.listener(|bar, _, _, cx| bar.cycle_repeat(cx)))
                .test_support(),
            )
    }

    fn render_control(
        id: &'static str,
        icon: IconName,
        size: f32,
        color: impl Into<Hsla>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        div()
            .id(id)
            .flex_none()
            .cursor_pointer()
            .hover(|style| style.opacity(HOVER_OPACITY))
            .child(svg().path(icon.path()).size(px(size)).text_color(color))
    }

    fn render_time(&self, label: SharedString, cx: &App) -> impl IntoElement {
        div()
            .w(px(TIME_WIDTH))
            .flex_none()
            .text_size(px(TIME_SIZE))
            .text_color(palette(cx).muted_text)
            .font_features(self.tabular.clone())
            .child(label)
    }

    fn render_progress(&self, cx: &App) -> impl IntoElement {
        let total = self
            .duration()
            .map_or_else(|| UNKNOWN_TIME.to_owned(), format_duration);
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(PROGRESS_GAP))
            .child(self.render_time(format_duration(self.position).into(), cx))
            .child(
                div()
                    .id(PROGRESS_ID)
                    .test_support()
                    .flex_1()
                    .child(render_line(&self.progress, self.duration().is_none(), cx)),
            )
            .child(self.render_time(total.into(), cx))
    }

    fn render_volume(&self, cx: &App) -> impl IntoElement {
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(VOLUME_GAP))
            .child(
                svg()
                    .path(IconName::Volume.path())
                    .size(px(CONTROL_ICON_SIZE))
                    .text_color(palette(cx).text),
            )
            .child(div().id(VOLUME_ID).w(px(VOLUME_WIDTH)).child(render_line(
                &self.volume,
                false,
                cx,
            )))
    }
}

impl Render for PlayerBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        match self.sheet {
            Sheet::Closed => self.render_bar(cx),
            Sheet::Open | Sheet::Closing => self.render_sheet(cx),
        }
    }
}

impl PlayerBar {
    fn render_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(track) = self.current().cloned() else {
            return div().into_any_element();
        };
        div()
            .id(BAR_ID)
            .test_support()
            .block_mouse_except_scroll()
            .relative()
            .h(px(BAR_HEIGHT))
            .w_full()
            .overflow_hidden()
            .rounded(px(BAR_RADIUS))
            .border_1()
            .border_color(palette(cx).glass_edge)
            .bg(linear_gradient(
                GLASS_ANGLE,
                linear_color_stop(palette(cx).glass_top, 0.0),
                linear_color_stop(palette(cx).glass_bottom, 1.0),
            ))
            .shadow(vec![
                BoxShadow {
                    color: palette(cx).shadow.into(),
                    offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
                    blur_radius: px(SHADOW_BLUR),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: palette(cx).shadow_near.into(),
                    offset: point(px(0.0), px(SHADOW_NEAR_OFFSET_Y)),
                    blur_radius: px(SHADOW_NEAR_BLUR),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: palette(cx).glass_highlight.into(),
                    offset: point(px(0.0), px(HIGHLIGHT_OFFSET_Y)),
                    blur_radius: px(0.0),
                    spread_radius: px(HIGHLIGHT_SPREAD),
                    inset: true,
                },
            ])
            .child(
                div()
                    .relative()
                    .size_full()
                    .pl(px(BAR_PADDING_LEFT))
                    .pr(px(BAR_PADDING_RIGHT))
                    .flex()
                    .items_center()
                    .gap(px(BAR_GAP))
                    .child(self.render_track(&track, cx))
                    .child(self.render_controls(BAR_CONTROLS, cx))
                    .child(self.render_progress(cx))
                    .child(self.render_volume(cx))
                    .child(
                        render_round_button(
                            EXPAND_ID,
                            IconName::Expand,
                            EXPAND_SIZE,
                            CONTROL_ICON_SIZE,
                            cx,
                        )
                        .on_click(cx.listener(|bar, _, _, cx| bar.expand(cx)))
                        .test_support(),
                    ),
            )
            .into_any_element()
    }
}

fn mode_color(active: bool, cx: &App) -> Rgba {
    if active {
        palette(cx).text
    } else {
        palette(cx).muted_control
    }
}
