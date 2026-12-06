use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, IntoElement, ParentElement, Styled, div, px,
};
use loom_domain::PlaybackState;

use crate::theme::palette;

const BAR_WIDTH: f32 = 2.0;
const BAR_GAP: f32 = 1.5;
const BAR_MIN: f32 = 3.0;
const BAR_MAX: f32 = 11.0;
const RESTING_HEIGHTS: [f32; 3] = [6.0, 10.0, 7.0];
const PHASES: [f32; 3] = [0.0, 0.3, 0.55];
const BAR_PERIOD: Duration = Duration::from_millis(900);
const BAR_ANIMATION_ID: &str = "playing-bar";
const HALF: f32 = 0.5;

pub(super) fn render_playing_mark(state: PlaybackState, cx: &App) -> AnyElement {
    let color = palette(cx).playing_accent;
    let bars = RESTING_HEIGHTS.iter().enumerate().map(|(index, &resting)| {
        let bar = div()
            .w(px(BAR_WIDTH))
            .h(px(resting))
            .rounded_full()
            .bg(color);
        if !animates(state) {
            return bar.into_any_element();
        }
        bar.with_animation(
            (BAR_ANIMATION_ID, index),
            Animation::new(BAR_PERIOD).repeat(),
            move |bar, progress| bar.h(px(bar_height(index, progress))),
        )
        .into_any_element()
    });
    div()
        .flex_none()
        .flex()
        .items_end()
        .gap(px(BAR_GAP))
        .children(bars)
        .into_any_element()
}

const fn animates(state: PlaybackState) -> bool {
    matches!(state, PlaybackState::Playing)
}

fn bar_height(index: usize, progress: f32) -> f32 {
    let phase = PHASES.get(index).copied().unwrap_or_default();
    let swing = HALF - HALF * (TAU * (progress + phase)).cos();
    BAR_MIN + (BAR_MAX - BAR_MIN) * swing
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: u16 = 100;
    const NEAR_END: f32 = 0.1;

    fn cycle(index: usize) -> impl Iterator<Item = f32> {
        (0..=SAMPLES).map(move |step| bar_height(index, f32::from(step) / f32::from(SAMPLES)))
    }

    #[test]
    fn each_bar_rises_and_falls_within_its_range() {
        for index in 0..RESTING_HEIGHTS.len() {
            let heights: Vec<f32> = cycle(index).collect();
            let lowest = heights.iter().copied().fold(f32::MAX, f32::min);
            let highest = heights.iter().copied().fold(f32::MIN, f32::max);

            assert!(lowest >= BAR_MIN && highest <= BAR_MAX, "bar {index}");
            assert!(
                lowest - BAR_MIN < NEAR_END,
                "bar {index} reaches the bottom"
            );
            assert!(BAR_MAX - highest < NEAR_END, "bar {index} reaches the top");
        }
    }

    #[test]
    fn the_bars_move_out_of_step() {
        let [first, second, third] = [0, 1, 2].map(|index| bar_height(index, 0.0));

        assert!((first - second).abs() > NEAR_END);
        assert!((second - third).abs() > NEAR_END);
        assert!((first - third).abs() > NEAR_END);
    }

    #[test]
    fn only_playing_music_moves_the_bars() {
        assert!(animates(PlaybackState::Playing));
        for still in [
            PlaybackState::Paused,
            PlaybackState::Loading,
            PlaybackState::Stopped,
        ] {
            assert!(!animates(still), "{still:?}");
        }
    }
}
