use std::borrow::Cow;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{PlaybackState, StreamHealth, StreamInterruption};
use rune::{Cursor, El, Spring, Tx, el, icon, row, text};

use super::sheet::SheetScale;
use super::{Player, Shell};
use crate::background::Change;
use crate::shell::PageId;
use crate::theme::gpui_text_style;
use crate::visual::{shadow_md, spinner};
use crate::{IconName, Palette, Rgba, Task};

pub(in crate::shell) const STREAM_STATUS_KEY: &str = "player-stream-status";
pub(in crate::shell) const SHEET_STREAM_STATUS_KEY: &str = "now-playing-stream-status";
pub(super) const RETRY_ICON_KEY: &str = "stream-status-retry-icon";
pub(in crate::shell) const RECOVERY_BANNER_DURATION: Duration = Duration::from_millis(2_500);
const RECOVERY_TASK: &str = "loom-stream-recovery";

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

const SPINNER_SIZE: f32 = 12.0;
const BORDER_WIDTH: f32 = 1.0;
const MEDIUM: f32 = 500.0;
const HOVER_OPACITY: f32 = 0.85;
const HALF: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum StatusPlacement {
    Bar,
    Sheet(SheetScale),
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
    pub(super) label: Cow<'static, str>,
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

struct PillMetrics {
    height: f32,
    padding_x: f32,
    gap: f32,
    text_size: f32,
    marker_size: f32,
    retry_icon_size: f32,
}

impl PillMetrics {
    fn for_placement(placement: StatusPlacement) -> Self {
        match placement {
            StatusPlacement::Bar => Self {
                height: BAR_PILL_HEIGHT,
                padding_x: BAR_PILL_PADDING_X,
                gap: BAR_PILL_GAP,
                text_size: BAR_PILL_TEXT_SIZE,
                marker_size: BAR_MARKER_SIZE,
                retry_icon_size: BAR_RETRY_ICON_SIZE,
            },
            StatusPlacement::Sheet(scale) => Self {
                height: scale.px(SHEET_PILL_HEIGHT),
                padding_x: scale.px(SHEET_PILL_PADDING_X),
                gap: scale.px(SHEET_PILL_GAP),
                text_size: scale.px(SHEET_PILL_TEXT_SIZE),
                marker_size: scale.px(SHEET_MARKER_SIZE),
                retry_icon_size: scale.px(SHEET_RETRY_ICON_SIZE),
            },
        }
    }
}

#[derive(Default)]
pub(super) struct StreamStatus {
    pub(super) health: StreamHealth,
    disruption_pending: bool,
    recovered: bool,
    recovery_clear: Option<Task>,
}

impl StreamStatus {
    pub(super) fn clear(&mut self) {
        self.health = StreamHealth::Healthy;
        self.disruption_pending = false;
        self.recovered = false;
        self.recovery_clear = None;
    }

    pub(super) fn presentation(&self) -> Option<StatusPresentation> {
        status_presentation(self.health, self.recovered)
    }

    pub(super) fn should_announce_recovery(&self, state: PlaybackState) -> bool {
        self.health == StreamHealth::Healthy
            && self.disruption_pending
            && state == PlaybackState::Playing
    }
}

pub(super) fn status_presentation(
    health: StreamHealth,
    recovered: bool,
) -> Option<StatusPresentation> {
    match health {
        StreamHealth::Healthy if recovered => Some(StatusPresentation {
            label: Cow::Borrowed(RESUMED_LABEL),
            tone: StatusTone::Recovered,
            busy: false,
            retryable: false,
        }),
        StreamHealth::Healthy => None,
        StreamHealth::Buffering => Some(StatusPresentation {
            label: Cow::Borrowed(BUFFERING_LABEL),
            tone: StatusTone::Buffering,
            busy: true,
            retryable: false,
        }),
        StreamHealth::Stalled => Some(StatusPresentation {
            label: Cow::Borrowed(STALLED_LABEL),
            tone: StatusTone::Warning,
            busy: true,
            retryable: true,
        }),
        StreamHealth::Reconnecting {
            attempt,
            max_attempts,
        } => Some(StatusPresentation {
            label: Cow::Owned(format!("Reconnecting ({attempt}/{max_attempts})…")),
            tone: StatusTone::Warning,
            busy: true,
            retryable: true,
        }),
        StreamHealth::Interrupted(reason) => Some(StatusPresentation {
            label: Cow::Borrowed(interruption_label(reason)),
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
    const fn for_tone(tone: StatusTone, palette: &Palette) -> Self {
        match tone {
            StatusTone::Buffering => Self {
                background: palette.icon_surface,
                border: palette.border,
                text: palette.muted_text,
                marker: palette.muted_text,
            },
            StatusTone::Warning => Self {
                background: palette.warning_surface,
                border: palette.warning_border,
                text: palette.warning_text,
                marker: palette.warning,
            },
            StatusTone::Error => Self {
                background: palette.danger_surface,
                border: palette.danger_border,
                text: palette.danger_text,
                marker: palette.danger,
            },
            StatusTone::Recovered => Self {
                background: palette.positive_surface,
                border: palette.border,
                text: palette.text,
                marker: palette.playing_accent,
            },
        }
    }
}

pub(super) fn render(
    player: &Player,
    key: &'static str,
    placement: StatusPlacement,
    palette: &Palette,
    scale: f32,
) -> Option<El> {
    let presentation = player.stream_status.presentation()?;
    let colors = PillColors::for_tone(presentation.tone, palette);
    let metrics = PillMetrics::for_placement(placement);
    let leading = if presentation.busy {
        spinner(SPINNER_SIZE, colors.marker)
    } else {
        el().size(metrics.marker_size, metrics.marker_size)
            .shrink_by(0.0)
            .radius(metrics.marker_size * HALF)
            .fill(colors.marker.into())
    };
    let mut content = row()
        .shrink_by(0.0)
        .items_center()
        .gap(metrics.gap)
        .child(leading)
        .child(
            text(presentation.label.as_ref())
                .font(gpui_text_style(metrics.text_size, MEDIUM, scale))
                .color(colors.text.into()),
        );
    if presentation.retryable && !presentation.busy {
        content = content.child(
            icon(IconName::Refresh.icon(), metrics.retry_icon_size)
                .key(RETRY_ICON_KEY)
                .color(colors.text.into()),
        );
    }
    let pill = row()
        .key(key)
        .shrink_by(0.0)
        .h(metrics.height)
        .px(metrics.padding_x)
        .items_center()
        .radius(metrics.height * HALF)
        .border(BORDER_WIDTH, colors.border.into())
        .border_layout()
        .fill(colors.background.into());
    let pill = if placement == StatusPlacement::Bar {
        shadow_md(pill, palette)
    } else {
        pill
    };
    if !presentation.retryable {
        return Some(pill.child(content));
    }
    Some(
        row().shrink_by(0.0).hover_group_pointer().child(
            pill.role("button")
                .label(presentation.label.as_ref())
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .wheel_passes_below()
                .group_opacity(1.0, palette.hover_opacity(HOVER_OPACITY))
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.retry_stream())
                .child(content),
        ),
    )
}

impl Shell {
    pub(super) fn on_stream_health(&mut self, owner: PageId, health: StreamHealth) -> bool {
        let Some((state, changed)) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
            .map(|player| {
                let previous = player.stream_status.health;
                let changed = previous != health;
                player.stream_status.health = health;
                if StreamHealth::indicates_recovery_from(health) {
                    player.stream_status.disruption_pending = true;
                }
                if health != StreamHealth::Healthy {
                    player.stream_status.recovered = false;
                    player.stream_status.recovery_clear = None;
                }
                (player.state, changed)
            })
        else {
            return false;
        };
        if self.maybe_announce_recovery(owner, state) {
            return true;
        }
        changed
    }

    pub(super) fn maybe_announce_recovery(&mut self, owner: PageId, state: PlaybackState) -> bool {
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return false;
        };
        if player.stream_status.health == StreamHealth::Healthy
            && matches!(state, PlaybackState::Paused | PlaybackState::Stopped)
        {
            player.stream_status.disruption_pending = false;
            return false;
        }
        if !player.stream_status.should_announce_recovery(state) {
            return false;
        }
        player.stream_status.disruption_pending = false;
        player.stream_status.recovered = true;
        let task = self.background.run_after(
            RECOVERY_TASK,
            RECOVERY_BANNER_DURATION,
            || (),
            move |shell, (), _| {
                let Some(player) = shell
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                else {
                    return Change::Silent;
                };
                player.stream_status.recovery_clear = None;
                if !player.stream_status.recovered {
                    return Change::Silent;
                }
                player.stream_status.recovered = false;
                Change::Visible
            },
        );
        match task {
            Ok(task) => {
                if let Some(player) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.stream_status.recovery_clear = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule stream recovery dismissal");
            }
        }
        true
    }

    pub(super) fn retry_stream(&self) {
        if let Some(player) = self.player() {
            player.send(Command::Retry);
        }
    }
}

#[cfg(test)]
mod tests;
