use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    App, Context, FontWeight, Hsla, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    Render, Rgba, SharedString, StatefulInteractiveElement, Styled, StyledImage, TestSupportExt,
    Window, div, img, px, svg,
};
use loom_audio::Command;
use loom_domain::{PlaybackState, RepeatMode, ShuffleMode, Track};

pub(in crate::app_shell) const ARTIST_LINK_ID: &str = "player-artist-link";

use super::stream_status::{STREAM_STATUS_ID, StatusPlacement};
use super::{
    EXPAND_ID, NEXT_ID, PREVIOUS_ID, PROGRESS_ID, PlayerBar, REPEAT_ID, SHUFFLE_ID, Sheet,
    TOGGLE_ID,
};
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::artist_links::render_artist_links;
use crate::app_shell::glass::glass_surface;
use crate::app_shell::line_slider::render_line;
use crate::app_shell::marquee::render_marquee;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const BAR_ID: &str = "player-bar";
pub(in crate::app_shell) const VOLUME_ID: &str = "player-volume";
pub(super) const UNKNOWN_TIME: &str = "–:––";
const LIVE_LABEL: &str = "LIVE";

const HOVER_OPACITY: f32 = 0.6;

const BAR_HEIGHT: f32 = 60.0;
const BAR_RADIUS: f32 = 16.0;
const STATUS_BAR_GAP: f32 = 8.0;
const BAR_PADDING_LEFT: f32 = 8.0;
const BAR_PADDING_RIGHT: f32 = 12.0;
const BAR_GAP: f32 = 20.0;
const COVER_SIZE: f32 = 44.0;
const COVER_RADIUS: f32 = 8.0;
const TRACK_WIDTH: f32 = 200.0;
const TRACK_GAP: f32 = 14.0;
const TITLE_MARQUEE_ID: &str = "player-title-marquee";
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
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(render_marquee(
                        TITLE_MARQUEE_ID,
                        SharedString::from(track.title.clone()),
                        px(TITLE_SIZE),
                        FontWeight::MEDIUM,
                        self.state,
                    ))
                    .when(track.artists.display.is_some(), |info| {
                        info.child(
                            render_artist_links(ARTIST_LINK_ID, &track.artists, cx)
                                .text_size(px(ARTIST_SIZE))
                                .text_color(palette(cx).muted_text),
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
        let total = self.total_label();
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
            .child(self.render_time(total, cx))
    }

    pub(in crate::app_shell) fn total_label(&self) -> SharedString {
        if self.current().is_some_and(Track::is_live) {
            return SharedString::new_static(LIVE_LABEL);
        }
        self.duration().map_or_else(
            || SharedString::new_static(UNKNOWN_TIME),
            |duration| format_duration(duration).into(),
        )
    }

    fn render_volume(&self, cx: &Context<Self>) -> impl IntoElement {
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
            .child(
                div()
                    .id(VOLUME_ID)
                    .test_support()
                    .w(px(VOLUME_WIDTH))
                    .child(render_line(&self.volume, false, cx)),
            )
    }
}

impl Render for PlayerBar {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (player, holder) = match self.sheet {
            Sheet::Closed => (self.render_bar(cx), div().w_full()),
            Sheet::Open | Sheet::Closing => (self.render_sheet(cx), div().size_full()),
        };
        match self.render_output_menu(cx) {
            Some(menu) => holder.child(player).child(menu).into_any_element(),
            None => player,
        }
    }
}

impl PlayerBar {
    fn render_bar(&self, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let Some(track) = self.current().cloned() else {
            return div().into_any_element();
        };
        let bar = div()
            .id(BAR_ID)
            .test_support()
            .block_mouse_except_scroll()
            .relative()
            .h(px(BAR_HEIGHT))
            .w_full()
            .overflow_hidden();
        let bar = glass_surface(bar, BAR_RADIUS, cx).child(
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
                .children(self.render_resume_offer(cx))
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
        );
        match self.render_stream_status(STREAM_STATUS_ID, StatusPlacement::Bar, cx) {
            Some(status) => div()
                .w_full()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(STATUS_BAR_GAP))
                .child(status)
                .child(bar)
                .into_any_element(),
            None => bar.into_any_element(),
        }
    }
}

fn mode_color(active: bool, cx: &App) -> Rgba {
    if active {
        palette(cx).text
    } else {
        palette(cx).muted_control
    }
}
