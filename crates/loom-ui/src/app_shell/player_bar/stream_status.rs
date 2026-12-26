use std::time::Duration;

use gpui_kit::component::Sizable;
use gpui_kit::component::spinner::Spinner;
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, FontWeight, InteractiveElement, IntoElement, ParentElement, Rgba,
    SharedString, StatefulInteractiveElement, Styled, Task, TestSupportExt, div, px, svg,
};
use loom_audio::Command;
use loom_domain::{StreamHealth, StreamInterruption};

use super::PlayerBar;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const STREAM_STATUS_ID: &str = "player-stream-status";
pub(in crate::app_shell) const SHEET_STREAM_STATUS_ID: &str = "now-playing-stream-status";
pub(in crate::app_shell) const RECOVERY_BANNER_DURATION: Duration = Duration::from_millis(2_500);

const BAR_PILL_HEIGHT: f32 = 26.0;
const BAR_PILL_PADDING_X: f32 = 12.0;
const BAR_PILL_GAP: f32 = 7.0;
const BAR_PILL_TEXT_SIZE: f32 = 12.0;
const BAR_MARKER_SIZE: f32 = 7.0;
const BAR_RETRY_ICON_SIZE: f32 = 12.0;

const SHEET_PILL_HEIGHT: f32 = 22.0;
const SHEET_PILL_PADDING_X: f32 = 9.0;
const SHEET_PILL_GAP: f32 = 6.0;
const SHEET_PILL_TEXT_SIZE: f32 = 11.0;
const SHEET_MARKER_SIZE: f32 = 6.0;
const SHEET_RETRY_ICON_SIZE: f32 = 11.0;

const HOVER_OPACITY: f32 = 0.85;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusPlacement {
    Bar,
    Sheet,
}

const BUFFERING_LABEL: &str = "Buffering…";
const STALLED_LABEL: &str = "Stream stalled · Retry";
const CONNECTION_LOST_LABEL: &str = "Connection lost · Retry";
const TIMED_OUT_LABEL: &str = "Stream timed out · Retry";
const SERVER_UNREACHABLE_LABEL: &str = "Server unreachable · Retry";
const RESUMED_LABEL: &str = "Stream resumed";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum StatusTone {
    Buffering,
    Warning,
    Error,
    Recovered,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StatusPresentation {
    pub(super) label: SharedString,
    pub(super) tone: StatusTone,
    pub(super) busy: bool,
    pub(super) retryable: bool,
}

struct PillColors {
    background: Rgba,
    border: Rgba,
    text: Rgba,
    marker: Rgba,
}

#[derive(Default)]
pub(super) struct StreamStatus {
    pub(super) health: StreamHealth,
    recovered: bool,
    recovery_clear: Option<Task<()>>,
}

impl StreamStatus {
    pub(super) fn clear(&mut self) {
        self.health = StreamHealth::Healthy;
        self.recovered = false;
        self.recovery_clear = None;
    }

    pub(super) fn presentation(&self) -> Option<StatusPresentation> {
        status_presentation(self.health, self.recovered)
    }
}

pub(super) fn status_presentation(
    health: StreamHealth,
    recovered: bool,
) -> Option<StatusPresentation> {
    match health {
        StreamHealth::Healthy if recovered => Some(StatusPresentation {
            label: SharedString::new_static(RESUMED_LABEL),
            tone: StatusTone::Recovered,
            busy: false,
            retryable: false,
        }),
        StreamHealth::Healthy => None,
        StreamHealth::Buffering => Some(StatusPresentation {
            label: SharedString::new_static(BUFFERING_LABEL),
            tone: StatusTone::Buffering,
            busy: true,
            retryable: false,
        }),
        StreamHealth::Stalled => Some(StatusPresentation {
            label: SharedString::new_static(STALLED_LABEL),
            tone: StatusTone::Warning,
            busy: true,
            retryable: true,
        }),
        StreamHealth::Reconnecting {
            attempt,
            max_attempts,
        } => Some(StatusPresentation {
            label: format!("Reconnecting ({attempt}/{max_attempts})…").into(),
            tone: StatusTone::Warning,
            busy: true,
            retryable: true,
        }),
        StreamHealth::Interrupted(reason) => Some(StatusPresentation {
            label: SharedString::new_static(interruption_label(reason)),
            tone: StatusTone::Error,
            busy: false,
            retryable: true,
        }),
    }
}

const fn interruption_label(reason: StreamInterruption) -> &'static str {
    match reason {
        StreamInterruption::ConnectionLost => CONNECTION_LOST_LABEL,
        StreamInterruption::TimedOut => TIMED_OUT_LABEL,
        StreamInterruption::ServerUnreachable => SERVER_UNREACHABLE_LABEL,
    }
}

impl PillColors {
    fn for_tone(tone: StatusTone, cx: &App) -> Self {
        let theme = palette(cx);
        match tone {
            StatusTone::Buffering => Self {
                background: theme.icon_surface,
                border: theme.border,
                text: theme.muted_text,
                marker: theme.muted_text,
            },
            StatusTone::Warning => Self {
                background: theme.warning_surface,
                border: theme.warning_border,
                text: theme.warning_text,
                marker: theme.warning,
            },
            StatusTone::Error => Self {
                background: theme.danger_surface,
                border: theme.danger_border,
                text: theme.danger_text,
                marker: theme.danger,
            },
            StatusTone::Recovered => Self {
                background: theme.positive_surface,
                border: theme.border,
                text: theme.text,
                marker: theme.playing_accent,
            },
        }
    }
}

impl PlayerBar {
    pub(super) fn on_stream_health(&mut self, health: StreamHealth, cx: &mut Context<Self>) {
        let previous = self.stream_status.health;
        self.stream_status.health = health;
        if health == StreamHealth::Healthy && StreamHealth::indicates_recovery_from(previous) {
            self.stream_status.recovered = true;
            self.stream_status.recovery_clear = Some(cx.spawn(async move |bar, cx| {
                cx.background_executor()
                    .timer(RECOVERY_BANNER_DURATION)
                    .await;
                if bar
                    .update(cx, |bar, cx| {
                        bar.stream_status.recovered = false;
                        cx.notify();
                    })
                    .is_err()
                {
                    tracing::debug!("the player bar closed before the recovery indicator expired");
                }
            }));
            return;
        }
        if health != StreamHealth::Healthy {
            self.stream_status.recovered = false;
            self.stream_status.recovery_clear = None;
        }
    }

    pub(super) fn retry_stream(&mut self, cx: &mut Context<Self>) {
        self.send(Command::Retry);
        cx.notify();
    }

    pub(super) fn render_stream_status(
        &self,
        id: &'static str,
        placement: StatusPlacement,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let presentation = self.stream_status.presentation()?;
        let colors = PillColors::for_tone(presentation.tone, cx);
        let (height, padding_x, gap, text_size, marker_size, retry_icon_size) = match placement {
            StatusPlacement::Bar => (
                BAR_PILL_HEIGHT,
                BAR_PILL_PADDING_X,
                BAR_PILL_GAP,
                BAR_PILL_TEXT_SIZE,
                BAR_MARKER_SIZE,
                BAR_RETRY_ICON_SIZE,
            ),
            StatusPlacement::Sheet => (
                SHEET_PILL_HEIGHT,
                SHEET_PILL_PADDING_X,
                SHEET_PILL_GAP,
                SHEET_PILL_TEXT_SIZE,
                SHEET_MARKER_SIZE,
                SHEET_RETRY_ICON_SIZE,
            ),
        };
        let leading = if presentation.busy {
            Spinner::new()
                .xsmall()
                .color(colors.marker.into())
                .into_any_element()
        } else {
            div()
                .size(px(marker_size))
                .flex_none()
                .rounded_full()
                .bg(colors.marker)
                .into_any_element()
        };
        let pill = div()
            .id(id)
            .test_support()
            .flex_none()
            .h(px(height))
            .px(px(padding_x))
            .flex()
            .items_center()
            .gap(px(gap))
            .rounded_full()
            .border_1()
            .border_color(colors.border)
            .bg(colors.background)
            .when(placement == StatusPlacement::Bar, Styled::shadow_md)
            .text_size(px(text_size))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text)
            .child(leading)
            .child(presentation.label)
            .when(presentation.retryable && !presentation.busy, |pill| {
                pill.child(
                    svg()
                        .path(IconName::Refresh.path())
                        .size(px(retry_icon_size))
                        .flex_none()
                        .text_color(colors.text),
                )
            });
        if !presentation.retryable {
            return Some(pill.into_any_element());
        }
        Some(
            pill.cursor_pointer()
                .hover(|style| style.opacity(HOVER_OPACITY))
                .on_click(cx.listener(|bar, _, _, cx| bar.retry_stream(cx)))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{PlaybackEvent, PlaybackState, StreamHealth, StreamInterruption};

    use super::{
        RECOVERY_BANNER_DURATION, SHEET_STREAM_STATUS_ID, STREAM_STATUS_ID, StatusTone,
        status_presentation,
    };
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::player_bar::EXPAND_ID;
    use crate::app_shell::player_bar::sheet::SHEET_SLIDE;
    use crate::app_shell::player_bar::tests::{deliver, last_command, start_first_track};
    use crate::app_shell::player_bar::view::BAR_ID;
    use crate::app_shell::test_support::{click, open_first_album};

    fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    #[test]
    fn maps_every_stream_health_state_to_its_presentation() {
        assert_eq!(status_presentation(StreamHealth::Healthy, false), None);

        let recovered = status_presentation(StreamHealth::Healthy, true);
        assert_eq!(
            recovered.as_ref().map(|item| item.tone),
            Some(StatusTone::Recovered)
        );
        assert_eq!(recovered.as_ref().map(|item| item.retryable), Some(false));

        let buffering = status_presentation(StreamHealth::Buffering, false);
        assert_eq!(
            buffering.as_ref().map(|item| item.tone),
            Some(StatusTone::Buffering)
        );
        assert_eq!(buffering.as_ref().map(|item| item.busy), Some(true));
        assert_eq!(buffering.as_ref().map(|item| item.retryable), Some(false));

        let stalled = status_presentation(StreamHealth::Stalled, false);
        assert_eq!(
            stalled.as_ref().map(|item| item.tone),
            Some(StatusTone::Warning)
        );
        assert_eq!(stalled.as_ref().map(|item| item.retryable), Some(true));

        let reconnecting = status_presentation(
            StreamHealth::Reconnecting {
                attempt: 2,
                max_attempts: 3,
            },
            false,
        );
        assert_eq!(
            reconnecting.as_ref().map(|item| item.label.as_ref()),
            Some("Reconnecting (2/3)…")
        );
        assert_eq!(reconnecting.as_ref().map(|item| item.retryable), Some(true));

        let interrupted = status_presentation(
            StreamHealth::Interrupted(StreamInterruption::ConnectionLost),
            false,
        );
        assert_eq!(
            interrupted.as_ref().map(|item| item.tone),
            Some(StatusTone::Error)
        );
        assert_eq!(
            interrupted.as_ref().map(|item| item.label.as_ref()),
            Some("Connection lost · Retry")
        );
        assert_eq!(interrupted.as_ref().map(|item| item.retryable), Some(true));
    }

    #[gpui::test]
    fn normal_playback_and_manual_pause_show_no_stream_status_indicator(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        assert!(!shows(cx, opened.window, STREAM_STATUS_ID));

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
        );

        assert!(!shows(cx, opened.window, STREAM_STATUS_ID));
    }

    #[gpui::test]
    fn shows_stream_disruptions_retries_on_click_and_clears_after_recovery(
        cx: &mut TestAppContext,
    ) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, bar)) = started else { return };

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Buffering)],
        );
        assert!(shows(cx, opened.window, STREAM_STATUS_ID));

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StreamHealthChanged(StreamHealth::Stalled)],
        );
        assert!(shows(cx, opened.window, STREAM_STATUS_ID));

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::StateChanged(PlaybackState::Paused),
                PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                    StreamInterruption::ConnectionLost,
                )),
            ],
        );
        assert!(shows(cx, opened.window, STREAM_STATUS_ID));

        assert!(click(cx, opened.window, STREAM_STATUS_ID).is_some());
        assert_eq!(last_command(&opened), Some(Command::Retry));

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::StreamHealthChanged(StreamHealth::Healthy),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        assert!(
            shows(cx, opened.window, STREAM_STATUS_ID),
            "briefly shows the recovery confirmation"
        );
        assert_eq!(
            cx.read(|cx| bar.read(cx).stream_status.presentation().map(|p| p.tone)),
            Some(StatusTone::Recovered)
        );

        cx.executor().advance_clock(RECOVERY_BANNER_DURATION);
        cx.run_until_parked();

        assert!(!shows(cx, opened.window, STREAM_STATUS_ID));
    }

    #[gpui::test]
    fn shows_the_stream_status_in_the_now_playing_sheet(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };
        assert!(click(cx, opened.window, EXPAND_ID).is_some());
        cx.executor().advance_clock(SHEET_SLIDE);
        cx.run_until_parked();

        assert!(!shows(cx, opened.window, SHEET_STREAM_STATUS_ID));

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StreamHealthChanged(
                StreamHealth::Interrupted(StreamInterruption::ServerUnreachable),
            )],
        );

        assert!(shows(cx, opened.window, SHEET_STREAM_STATUS_ID));
        assert!(click(cx, opened.window, SHEET_STREAM_STATUS_ID).is_some());
        assert_eq!(last_command(&opened), Some(Command::Retry));
    }

    #[gpui::test]
    fn starting_a_track_while_offline_reveals_the_player_bar_with_the_error(
        cx: &mut TestAppContext,
    ) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, track_id(0)).is_some());
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::StateChanged(PlaybackState::Paused),
                PlaybackEvent::StreamHealthChanged(StreamHealth::Interrupted(
                    StreamInterruption::ConnectionLost,
                )),
            ],
        );

        assert!(shows(cx, opened.window, BAR_ID));
        assert!(shows(cx, opened.window, STREAM_STATUS_ID));
    }
}
