use gpui_kit::base::slider::{Slider, SliderIndicator, SliderState, SliderTrack};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, BoxShadow, Context, Entity, FontWeight, Hsla, InteractiveElement, IntoElement, ObjectFit,
    ParentElement, Render, Rgba, SharedString, StatefulInteractiveElement, Styled, StyledImage,
    TestSupportExt, Window, div, img, linear_color_stop, linear_gradient, point, px, relative,
    rgba, svg,
};
use loom_audio::Command;
use loom_domain::{PlaybackState, RepeatMode, ShuffleMode, Track};

use super::{NEXT_ID, PREVIOUS_ID, PROGRESS_ID, PlayerBar, REPEAT_ID, SHUFFLE_ID, TOGGLE_ID};
use crate::app_shell::album_detail::format_duration;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const BAR_ID: &str = "player-bar";
const VOLUME_ID: &str = "player-volume";
const UNKNOWN_TIME: &str = "–:––";

const GLASS_TOP: u32 = 0xffff_ffeb;
const GLASS_BOTTOM: u32 = 0xf4f4_f6de;
const GLASS_EDGE: u32 = 0x0000_0012;
const GLASS_HIGHLIGHT: u32 = 0xffff_fff2;
const SHADOW: u32 = 0x0000_001c;
const SHADOW_NEAR: u32 = 0x0000_000f;
const GLASS_ANGLE: f32 = 180.0;
const LINE_TRACK: u32 = 0x1818_1b1f;
const MUTED_CONTROL: u32 = 0x7171_7aff;
const HOVER_OPACITY: f32 = 0.6;

const BAR_HEIGHT: f32 = 60.0;
const BAR_RADIUS: f32 = 16.0;
const BAR_PADDING_LEFT: f32 = 8.0;
const BAR_PADDING_RIGHT: f32 = 18.0;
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
const CONTROLS_GAP: f32 = 15.0;
const CONTROL_ICON_SIZE: f32 = 15.0;
const TOGGLE_SIZE: f32 = 34.0;
const TOGGLE_ICON_SIZE: f32 = 13.0;
const TIME_SIZE: f32 = 11.0;
const TIME_WIDTH: f32 = 34.0;
const PROGRESS_GAP: f32 = 8.0;
const LINE_HIT_HEIGHT: f32 = 16.0;
const LINE_HEIGHT: f32 = 3.0;
const VOLUME_WIDTH: f32 = 64.0;
const VOLUME_GAP: f32 = 8.0;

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
                    .bg(palette::icon_surface())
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
                                .text_color(palette::muted_text())
                                .truncate()
                                .child(artist),
                        )
                    }),
            )
    }

    fn render_controls(&self, cx: &Context<Self>) -> impl IntoElement {
        let toggle_icon = match self.state {
            PlaybackState::Playing | PlaybackState::Loading => IconName::Pause,
            PlaybackState::Paused | PlaybackState::Stopped => IconName::Play,
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(CONTROLS_GAP))
            .child(
                Self::render_control(
                    SHUFFLE_ID,
                    IconName::Shuffle,
                    mode_color(self.shuffle == ShuffleMode::On),
                )
                .on_click(cx.listener(|bar, _, _, cx| bar.toggle_shuffle(cx)))
                .test_support(),
            )
            .child(
                Self::render_control(PREVIOUS_ID, IconName::Previous, palette::text())
                    .on_click(cx.listener(|bar, _, _, _| bar.send(Command::Previous)))
                    .test_support(),
            )
            .child(
                div()
                    .id(TOGGLE_ID)
                    .test_support()
                    .size(px(TOGGLE_SIZE))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded_full()
                    .cursor_pointer()
                    .bg(palette::text())
                    .on_click(cx.listener(|bar, _, _, _| bar.toggle()))
                    .child(
                        svg()
                            .path(toggle_icon.path())
                            .size(px(TOGGLE_ICON_SIZE))
                            .text_color(palette::surface()),
                    ),
            )
            .child(
                Self::render_control(NEXT_ID, IconName::Next, palette::text())
                    .on_click(cx.listener(|bar, _, _, _| bar.send(Command::Next)))
                    .test_support(),
            )
            .child(
                Self::render_control(
                    REPEAT_ID,
                    IconName::Repeat,
                    mode_color(self.repeat != RepeatMode::Off),
                )
                .on_click(cx.listener(|bar, _, _, cx| bar.cycle_repeat(cx)))
                .test_support(),
            )
    }

    fn render_control(
        id: &'static str,
        icon: IconName,
        color: impl Into<Hsla>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        div()
            .id(id)
            .flex_none()
            .cursor_pointer()
            .hover(|style| style.opacity(HOVER_OPACITY))
            .child(
                svg()
                    .path(icon.path())
                    .size(px(CONTROL_ICON_SIZE))
                    .text_color(color),
            )
    }

    fn render_time(&self, label: SharedString) -> impl IntoElement {
        div()
            .w(px(TIME_WIDTH))
            .flex_none()
            .text_size(px(TIME_SIZE))
            .text_color(palette::muted_text())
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
            .child(self.render_time(format_duration(self.position).into()))
            .child(
                div()
                    .id(PROGRESS_ID)
                    .test_support()
                    .flex_1()
                    .child(render_line(&self.progress, self.duration().is_none(), cx)),
            )
            .child(self.render_time(total.into()))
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
                    .text_color(palette::text()),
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
        let Some(track) = self.current().cloned() else {
            return div().into_any_element();
        };
        div()
            .id(BAR_ID)
            .test_support()
            .relative()
            .h(px(BAR_HEIGHT))
            .w_full()
            .overflow_hidden()
            .rounded(px(BAR_RADIUS))
            .border_1()
            .border_color(rgba(GLASS_EDGE))
            .bg(linear_gradient(
                GLASS_ANGLE,
                linear_color_stop(rgba(GLASS_TOP), 0.0),
                linear_color_stop(rgba(GLASS_BOTTOM), 1.0),
            ))
            .shadow(vec![
                BoxShadow {
                    color: rgba(SHADOW).into(),
                    offset: point(px(0.0), px(SHADOW_OFFSET_Y)),
                    blur_radius: px(SHADOW_BLUR),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(SHADOW_NEAR).into(),
                    offset: point(px(0.0), px(SHADOW_NEAR_OFFSET_Y)),
                    blur_radius: px(SHADOW_NEAR_BLUR),
                    spread_radius: px(0.0),
                    inset: false,
                },
                BoxShadow {
                    color: rgba(GLASS_HIGHLIGHT).into(),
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
                    .child(self.render_controls(cx))
                    .child(self.render_progress(cx))
                    .child(self.render_volume(cx)),
            )
            .into_any_element()
    }
}

fn render_line(state: &Entity<SliderState>, disabled: bool, cx: &App) -> impl IntoElement {
    let filled = state.read(cx).percentage().end;
    Slider::new(state).disabled(disabled).w_full().child(
        SliderTrack::new(state)
            .disabled(disabled)
            .w_full()
            .h(px(LINE_HIT_HEIGHT))
            .flex()
            .items_center()
            .cursor_pointer()
            .child(
                SliderIndicator::new(state)
                    .relative()
                    .w_full()
                    .h(px(LINE_HEIGHT))
                    .rounded_full()
                    .bg(rgba(LINE_TRACK))
                    .child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left_0()
                            .w(relative(filled))
                            .rounded_full()
                            .bg(palette::text()),
                    ),
            ),
    )
}

fn mode_color(active: bool) -> Rgba {
    if active {
        palette::text()
    } else {
        rgba(MUTED_CONTROL)
    }
}
