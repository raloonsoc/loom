use std::sync::Arc;
use std::time::Duration;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Animation, AnimationExt, AnyElement, BoxShadow, Context, FontWeight, Image, InteractiveElement,
    IntoElement, ObjectFit, ParentElement, SharedString, StatefulInteractiveElement, Styled,
    StyledImage, TestSupportExt, div, ease_out_quint, img, point, px, relative, svg,
};

use super::view::{ControlSizes, render_round_button};
use super::{PlayerBar, Sheet, SheetChanged};
use crate::app_shell::album_detail::format_duration;
use crate::app_shell::line_slider::render_line;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const SHEET_ID: &str = "now-playing-sheet";
pub(in crate::app_shell) const COLLAPSE_ID: &str = "now-playing-collapse";
pub(in crate::app_shell) const NOW_PLAYING_LABEL: &str = "Now playing";
pub(in crate::app_shell) const SHEET_SLIDE: Duration = Duration::from_millis(320);
const SHEET_ANIMATION_ID: &str = "now-playing-slide";
const ARTIST_SEPARATOR: &str = " · ";
const REMAINING_PREFIX: &str = "-";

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
        self.sheet_generation += 1;
        if sheet != Sheet::Open {
            self.close_output_menu(cx);
        }
        cx.emit(SheetChanged);
        cx.notify();
    }

    pub(super) fn render_sheet(&self, cx: &mut Context<Self>) -> AnyElement {
        let backdrop = self
            .backdrop(cx)
            .map(|(cover, colors)| Self::render_backdrop(&cover, &colors, cx));
        let over_backdrop = backdrop.is_some();
        let sheet = div()
            .id(SHEET_ID)
            .test_support()
            .block_mouse_except_scroll()
            .relative()
            .size_full()
            .flex()
            .bg(palette(cx).sheet_surface)
            .children(backdrop)
            .child(self.render_playing_column(cx))
            .child(self.render_side_panel(over_backdrop, cx));
        let closing = self.sheet == Sheet::Closing;
        sheet
            .with_animation(
                (SHEET_ANIMATION_ID, self.sheet_generation),
                Animation::new(SHEET_SLIDE).with_easing(ease_out_quint()),
                move |sheet, progress| {
                    let shown = if closing { 1.0 - progress } else { progress };
                    sheet.top(relative(1.0 - shown))
                },
            )
            .into_any_element()
    }

    fn render_playing_column(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let column = div()
            .id("now-playing-column")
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
        let format_badge = self.render_format_badge(&track, cx);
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
                        .child(Self::render_cover(cover, cx))
                        .child(
                            div()
                                .pt(px(TITLE_TOP))
                                .text_size(px(TITLE_SIZE))
                                .font_weight(FontWeight::BOLD)
                                .truncate()
                                .child(SharedString::from(track.title)),
                        )
                        .child(
                            div()
                                .pt(px(SUBTITLE_TOP))
                                .text_size(px(SUBTITLE_SIZE))
                                .text_color(palette(cx).muted_text)
                                .truncate()
                                .child(subtitle),
                        )
                        .children(format_badge)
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
mod tests {
    use gpui_kit as gpui;

    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{
        AudioCodec, BitDepth, DecodedFormat, Hertz, PlaybackEvent, PlaybackState, TrackId,
    };

    use super::*;
    use crate::app_shell::player_bar::format_badge::FORMAT_BADGE_ID;
    use crate::app_shell::player_bar::tests::{
        FIRST_TRACK, deliver, last_command, start_first_track,
    };
    use crate::app_shell::player_bar::up_next::up_next_row;
    use crate::app_shell::player_bar::view::BAR_ID;
    use crate::app_shell::player_bar::{EXPAND_ID, TOGGLE_ID};
    use crate::app_shell::test_support::{FIRST_ALBUM_TITLE, OpenedAlbum, click};
    use crate::app_shell::title_bar::{BREADCRUMB_ROOT_ID, Breadcrumb};

    const SHUFFLED: [&str; 3] = ["album-0-track-3", "album-0-track-1", "album-0-track-4"];
    const AFTER_THE_JUMP: [&str; 2] = ["album-0-track-1", "album-0-track-4"];

    fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    fn queue_changed(ids: &[&str]) -> Option<PlaybackEvent> {
        let upcoming = ids
            .iter()
            .map(|&id| TrackId::try_from(id).ok())
            .collect::<Option<Vec<_>>>()?;
        Some(PlaybackEvent::QueueChanged {
            played: Vec::new(),
            upcoming,
        })
    }

    fn jump_to(id: &str) -> Option<Command> {
        TrackId::try_from(id).ok().map(Command::JumpTo)
    }

    fn expanded(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
        let (opened, _bar) = start_first_track(cx)?;
        click(cx, opened.window, EXPAND_ID)?;
        cx.update_window(opened.window, |_, window, cx| window.render_frame(cx))
            .ok()?;
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();
        Some(opened)
    }

    fn breadcrumb(opened: &OpenedAlbum, cx: &mut TestAppContext) -> Option<Breadcrumb> {
        cx.update(|cx| opened.shell.update(cx, |shell, cx| shell.breadcrumb(cx)))
    }

    #[gpui::test]
    fn the_expand_button_opens_the_sheet_and_hides_the_bar(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        assert!(shows(cx, opened.window, SHEET_ID));
        assert!(!shows(cx, opened.window, BAR_ID));
        assert_eq!(
            breadcrumb(&opened, cx).and_then(|breadcrumb| breadcrumb.leaf),
            Some(NOW_PLAYING_LABEL.into())
        );
    }

    #[gpui::test]
    fn the_sheet_shows_the_format_the_engine_decodes(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };
        assert!(
            !shows(cx, opened.window, FORMAT_BADGE_ID),
            "nothing is known about the format yet"
        );

        let decoded = DecodedFormat {
            codec: Some(AudioCodec::Flac),
            sample_rate: Hertz::try_from(44_100).ok(),
            bit_depth: BitDepth::try_from(16).ok(),
        };
        let reported = TrackId::try_from(FIRST_TRACK).map(|track| PlaybackEvent::StreamFormat {
            track,
            format: decoded,
        });
        deliver(&opened, cx, reported.into_iter().collect());

        assert!(shows(cx, opened.window, FORMAT_BADGE_ID));
    }

    #[gpui::test]
    fn up_next_follows_the_engine_queue_order(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        deliver(&opened, cx, queue_changed(&SHUFFLED).into_iter().collect());
        assert!(click(cx, opened.window, up_next_row(0)).is_some());
        assert_eq!(last_command(&opened), jump_to(SHUFFLED[0]));

        let started = TrackId::try_from(SHUFFLED[0]).map(PlaybackEvent::TrackStarted);
        deliver(
            &opened,
            cx,
            started
                .into_iter()
                .chain(queue_changed(&AFTER_THE_JUMP))
                .collect(),
        );
        assert!(click(cx, opened.window, up_next_row(0)).is_some());

        assert_eq!(last_command(&opened), jump_to(AFTER_THE_JUMP[0]));
    }

    #[gpui::test]
    fn the_sheet_play_button_toggles_playback(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, TOGGLE_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::Pause));
    }

    #[gpui::test]
    fn the_collapse_button_slides_the_sheet_away_and_shows_the_bar(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, COLLAPSE_ID).is_some());
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();

        assert!(!shows(cx, opened.window, SHEET_ID));
        assert!(shows(cx, opened.window, BAR_ID));
        assert_eq!(
            breadcrumb(&opened, cx).and_then(|breadcrumb| breadcrumb.leaf),
            Some(FIRST_ALBUM_TITLE.into())
        );
    }

    #[gpui::test]
    fn the_breadcrumb_root_collapses_the_sheet(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();

        assert!(!shows(cx, opened.window, SHEET_ID));
    }

    #[gpui::test]
    fn finishing_the_queue_closes_the_sheet(cx: &mut TestAppContext) {
        let opened = expanded(cx);
        assert!(opened.is_some(), "the sheet opens");
        let Some(opened) = opened else { return };

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::QueueFinished,
                PlaybackEvent::StateChanged(PlaybackState::Stopped),
            ],
        );

        assert!(!shows(cx, opened.window, SHEET_ID));
    }
}
