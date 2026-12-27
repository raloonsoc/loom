use std::f32::consts::TAU;
use std::time::{Duration, UNIX_EPOCH};

use loom_domain::PlaybackState;
use rune::{Cx, El, Spring, Transition, el, row};

use crate::Palette;

const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 1.5;
const BAR_MIN: f32 = 3.0;
const BAR_MAX: f32 = 11.0;
const RESTING_HEIGHTS: [f32; 3] = [6.0, 10.0, 7.0];
const PHASES: [f32; 3] = [0.0, 0.3, 0.55];
const BAR_PERIOD: Duration = Duration::from_millis(900);
const BAR_FPS: f32 = 24.0;
const BAR_ANIMATION_ID: &str = "playing-bar";
const HALF: f32 = 0.5;

#[must_use]
pub fn playing_mark<S: 'static>(
    key: impl Into<String>,
    playback: PlaybackState,
    palette: &Palette,
    cx: &Cx<S>,
) -> El {
    playing_bars(key, palette, playing_heights(playback, cx))
}

pub(crate) fn playing_heights<S: 'static>(playback: PlaybackState, cx: &Cx<S>) -> [f32; 3] {
    if playback != PlaybackState::Playing || !cx.window_focused() {
        RESTING_HEIGHTS
    } else {
        let progress = if cx.is_reduced_motion() {
            0.0
        } else {
            let now = cx.wall_time();
            cx.wake_at_wall_time(now + Duration::from_secs_f32(BAR_FPS.recip()));
            let elapsed = now.duration_since(UNIX_EPOCH).unwrap_or_default();
            let phase_nanos = elapsed.as_nanos() % BAR_PERIOD.as_nanos();
            let phase = Duration::from_nanos(u64::try_from(phase_nanos).unwrap_or_default());
            phase.as_secs_f32() / BAR_PERIOD.as_secs_f32()
        };
        PHASES.map(|phase| {
            let swing = HALF - HALF * (TAU * (progress + phase)).cos();
            BAR_MIN + (BAR_MAX - BAR_MIN) * swing
        })
    }
}

pub(crate) fn playing_bars(key: impl Into<String>, palette: &Palette, heights: [f32; 3]) -> El {
    row()
        .key(key.into())
        .shrink_by(0.0)
        .gap(BAR_GAP)
        .items_end()
        .motion(Spring::NONE)
        .transition(Transition::none())
        .a11y_hidden()
        .children(heights.into_iter().enumerate().map(|(index, height)| {
            el().key(format!("{BAR_ANIMATION_ID}-{index}"))
                .w(BAR_WIDTH)
                .h(height)
                .radius(BAR_WIDTH * HALF)
                .fill(palette.playing_accent.into())
        }))
}
