use std::f32::consts::TAU;
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, IntoElement, ParentElement, RenderOnce, Styled,
    Window, div, px,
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
const BAR_FPS: f32 = 24.0;
const BAR_ANIMATION_ID: &str = "playing-bar";
const HALF: f32 = 0.5;

pub(super) fn render_playing_mark(state: PlaybackState) -> AnyElement {
    PlayingMark { state }.into_any_element()
}

#[derive(IntoElement)]
struct PlayingMark {
    state: PlaybackState,
}

impl RenderOnce for PlayingMark {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let color = palette(cx).playing_accent;
        let moving = animates(self.state) && window.is_window_active();
        let bars = RESTING_HEIGHTS
            .iter()
            .enumerate()
            .map(move |(index, &resting)| {
                let bar = div()
                    .w(px(BAR_WIDTH))
                    .h(px(resting))
                    .rounded_full()
                    .bg(color);
                if !moving {
                    return bar.into_any_element();
                }
                bar.with_animation(
                    (BAR_ANIMATION_ID, index),
                    Animation::new(BAR_PERIOD)
                        .repeat_synced()
                        .with_max_fps(BAR_FPS),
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
    }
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

    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::TestAppContext;

    use crate::app_shell::player_bar::tests::start_first_track_from;
    use crate::app_shell::test_support::{FakeConnector, Redraws, set_window_active};

    const MOST_REDRAWS: usize = 24;

    #[gpui::test]
    fn a_playing_track_redraws_its_album_page_sparingly(cx: &mut TestAppContext) {
        let playing = start_first_track_from(cx, Arc::new(FakeConnector::default()));
        assert!(playing.is_some(), "a track plays");
        let Some((opened, bar)) = playing else { return };
        let page = opened.album_page(cx);
        assert!(page.is_some(), "the album page shows");
        let Some(page) = page else { return };
        let redraws = Redraws::default()
            .watch(&opened.shell, cx)
            .watch(&bar, cx)
            .watch(&page, cx);
        redraws.in_a_second(cx, opened.window);

        let measured = redraws.in_a_second(cx, opened.window);

        assert!(
            measured > 0 && measured <= MOST_REDRAWS,
            "{measured} redraws per second"
        );
    }

    #[gpui::test]
    fn the_bars_rest_while_the_window_is_inactive(cx: &mut TestAppContext) {
        let playing = start_first_track_from(cx, Arc::new(FakeConnector::default()));
        assert!(playing.is_some(), "a track plays");
        let Some((opened, bar)) = playing else { return };
        let page = opened.album_page(cx);
        assert!(page.is_some(), "the album page shows");
        let Some(page) = page else { return };
        let redraws = Redraws::default()
            .watch(&opened.shell, cx)
            .watch(&bar, cx)
            .watch(&page, cx);

        set_window_active(cx, opened.window, false);
        redraws.in_a_second(cx, opened.window);
        let inactive = redraws.in_a_second(cx, opened.window);
        set_window_active(cx, opened.window, true);
        redraws.in_a_second(cx, opened.window);
        let active = redraws.in_a_second(cx, opened.window);

        assert_eq!(inactive, 0, "{inactive} redraws per second while inactive");
        assert!(active > 0, "the bars move again once the window is active");
    }
}
