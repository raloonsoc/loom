use gpui_kit::component::slider::Slider;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ObjectFit, ParentElement, Render,
    SharedString, StatefulInteractiveElement, Styled, StyledImage, TestSupportExt, Window, div,
    img, px, svg,
};
use loom_audio::Command;
use loom_domain::{PlaybackState, Track};

use super::{NEXT_ID, PREVIOUS_ID, PROGRESS_ID, PlayerBar, TOGGLE_ID};
use crate::app_shell::album_detail::format_duration;
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const BAR_ID: &str = "player-bar";
const VOLUME_ID: &str = "player-volume";
const UNKNOWN_TIME: &str = "–:––";

const BAR_HEIGHT: f32 = 64.0;
const BAR_RADIUS: f32 = 14.0;
const BAR_PADDING_X: f32 = 10.0;
const BAR_GAP: f32 = 20.0;
const COVER_SIZE: f32 = 44.0;
const COVER_RADIUS: f32 = 8.0;
const TRACK_WIDTH: f32 = 220.0;
const TRACK_GAP: f32 = 12.0;
const TITLE_SIZE: f32 = 14.0;
const ARTIST_SIZE: f32 = 12.0;
const CONTROLS_GAP: f32 = 14.0;
const CONTROL_ICON_SIZE: f32 = 16.0;
const TOGGLE_SIZE: f32 = 36.0;
const TOGGLE_ICON_SIZE: f32 = 14.0;
const TIME_SIZE: f32 = 11.0;
const TIME_WIDTH: f32 = 40.0;
const PROGRESS_GAP: f32 = 10.0;
const VOLUME_WIDTH: f32 = 96.0;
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
                        frame.child(img(cover).size_full().object_fit(ObjectFit::Cover))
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
            .child(Self::render_control(
                PREVIOUS_ID,
                IconName::Previous,
                Command::Previous,
                cx,
            ))
            .child(
                div()
                    .id(TOGGLE_ID)
                    .test_support()
                    .size(px(TOGGLE_SIZE))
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
            .child(Self::render_control(
                NEXT_ID,
                IconName::Next,
                Command::Next,
                cx,
            ))
    }

    fn render_control(
        id: &'static str,
        icon: IconName,
        command: Command,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .test_support()
            .cursor_pointer()
            .text_color(palette::text())
            .hover(|style| style.text_color(palette::muted_text()))
            .on_click(cx.listener(move |bar, _, _, _| bar.send(command.clone())))
            .child(svg().path(icon.path()).size(px(CONTROL_ICON_SIZE)))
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

    fn render_progress(&self) -> impl IntoElement {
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
                    .child(Slider::new(&self.progress).disabled(self.duration().is_none())),
            )
            .child(self.render_time(total.into()))
    }

    fn render_volume(&self) -> impl IntoElement {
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
            .child(
                div()
                    .id(VOLUME_ID)
                    .w(px(VOLUME_WIDTH))
                    .child(Slider::new(&self.volume)),
            )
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
            .h(px(BAR_HEIGHT))
            .w_full()
            .px(px(BAR_PADDING_X))
            .flex()
            .items_center()
            .gap(px(BAR_GAP))
            .rounded(px(BAR_RADIUS))
            .border_1()
            .border_color(palette::border())
            .bg(palette::surface())
            .shadow_lg()
            .child(self.render_track(&track, cx))
            .child(self.render_controls(cx))
            .child(self.render_progress())
            .child(self.render_volume())
            .into_any_element()
    }
}
