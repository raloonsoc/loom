use std::f32::consts::TAU;
use std::sync::LazyLock;

use loom_domain::PlaybackState;
use rune::{Cx, Cycle, El, Spring, Transition, el, row};

use crate::{Palette, Rgba};

const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 1.5;
const BAR_MIN: f32 = 3.0;
const BAR_MAX: f32 = 11.0;
const RESTING_HEIGHTS: [f32; 3] = [6.0, 10.0, 7.0];
const PHASES: [f32; 3] = [0.0, 0.3, 0.55];
const BAR_PERIOD_SECONDS: f32 = 0.9;
const POSES: u8 = 11;
const STEPS: u8 = POSES * 2;
const SHOWN: f32 = 1.0;
const COLOR_LEVELS: f32 = 255.0;
const HIDDEN: f32 = 0.49 / COLOR_LEVELS;
const BAR_ANIMATION_ID: &str = "playing-bar";
const HALF: f32 = 0.5;

static TURNS: LazyLock<Vec<[(f32, f32); 10]>> =
    LazyLock::new(|| (0..POSES).map(turns_of).collect());

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MarkMotion {
    Resting,
    Dancing,
}

impl MarkMotion {
    pub(crate) fn of<S: 'static>(playback: PlaybackState, cx: &Cx<S>) -> Self {
        if playback == PlaybackState::Playing && cx.window_focused() {
            Self::Dancing
        } else {
            Self::Resting
        }
    }
}

#[must_use]
pub fn playing_mark<S: 'static>(
    key: impl Into<String>,
    playback: PlaybackState,
    palette: &Palette,
    cx: &Cx<S>,
) -> El {
    playing_bars(key, palette.playing_accent, MarkMotion::of(playback, cx))
}

pub(crate) fn playing_bars(key: impl Into<String>, ink: Rgba, motion: MarkMotion) -> El {
    row()
        .key(key.into())
        .shrink_by(0.0)
        .gap(BAR_GAP)
        .items_end()
        .motion(Spring::NONE)
        .transition(Transition::none())
        .a11y_hidden()
        .children((0..PHASES.len()).map(|index| match motion {
            MarkMotion::Resting => {
                bar(ink, RESTING_HEIGHTS[index]).key(format!("{BAR_ANIMATION_ID}-{index}"))
            }
            MarkMotion::Dancing => {
                dancing_bar(ink, PHASES[index]).key(format!("{BAR_ANIMATION_ID}-{index}"))
            }
        }))
}

fn bar(ink: Rgba, height: f32) -> El {
    el().w(BAR_WIDTH)
        .h(height)
        .radius(BAR_WIDTH * HALF)
        .fill(ink.into())
}

fn dancing_bar(ink: Rgba, phase: f32) -> El {
    el().w(BAR_WIDTH)
        .h(BAR_MAX)
        .children((0..POSES).zip(TURNS.iter()).map(|(pose, stops)| {
            let mut cycle = Cycle {
                period: BAR_PERIOD_SECONDS,
                phase: -phase,
                stops,
                still: HIDDEN,
                fps: f32::from(STEPS) / BAR_PERIOD_SECONDS,
            };
            cycle.still = cycle.sample(0.0);
            bar(ink, pose_height(pose))
                .pin(Some(0.0), None, None, Some(0.0))
                .a11y_hidden()
                .cycle(cycle)
        }))
}

fn pose_height(pose: u8) -> f32 {
    let turn = (f32::from(pose) + HALF) / f32::from(STEPS);
    BAR_MIN + (BAR_MAX - BAR_MIN) * (HALF - HALF * (TAU * turn).cos())
}

fn turns_of(pose: u8) -> [(f32, f32); 10] {
    let at = |step: u8| f32::from(step) / f32::from(STEPS);
    let (rising, falling) = (pose, STEPS - 1 - pose);
    let at_the_start = if rising == 0 { SHOWN } else { HIDDEN };
    [
        (0.0, at_the_start),
        (at(rising), HIDDEN),
        (at(rising), SHOWN),
        (at(rising + 1), SHOWN),
        (at(rising + 1), HIDDEN),
        (at(falling), HIDDEN),
        (at(falling), SHOWN),
        (at(falling + 1), SHOWN),
        (at(falling + 1), HIDDEN),
        (1.0, HIDDEN),
    ]
}

#[cfg(test)]
mod tests {
    use super::{BAR_MAX, BAR_MIN, HIDDEN, POSES, STEPS, TURNS, pose_height};
    use rune::Cycle;

    const MOMENTS: u16 = 1_000;

    fn shown_at(moment: f32) -> Vec<u8> {
        (0..POSES)
            .zip(TURNS.iter())
            .filter(|(_, stops)| {
                let cycle = Cycle {
                    period: 1.0,
                    phase: 0.0,
                    stops: stops.as_slice(),
                    still: 0.0,
                    fps: Cycle::DISPLAY_RATE,
                };
                cycle.sample(f64::from(moment)) > HIDDEN
            })
            .map(|(pose, _)| pose)
            .collect()
    }

    #[test]
    fn a_bar_shows_exactly_one_height_at_every_moment() {
        for moment in 0..MOMENTS {
            let shown = shown_at((f32::from(moment) + 0.3) / f32::from(MOMENTS));
            assert_eq!(shown.len(), 1, "{shown:?} at {moment}");
        }
        assert_eq!(shown_at(0.0), [0]);
    }

    #[test]
    fn a_bar_rises_to_the_top_and_falls_back() {
        let poses = (0..STEPS)
            .flat_map(|step| shown_at((f32::from(step) + 0.5) / f32::from(STEPS)))
            .collect::<Vec<_>>();
        let expected = (0..POSES).chain((0..POSES).rev()).collect::<Vec<_>>();
        assert_eq!(poses, expected);
        assert!(pose_height(0) - BAR_MIN < 0.1);
        assert!(BAR_MAX - pose_height(POSES - 1) < 0.1);
    }
}
