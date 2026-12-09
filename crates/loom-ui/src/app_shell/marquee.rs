use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Font, FontWeight, InteractiveElement, IntoElement,
    ParentElement, Pixels, RenderOnce, SharedString, Styled, TestSupportExt, TextRun, Window,
    canvas, div, px,
};
use loom_domain::PlaybackState;

const MARQUEE_GAP: f32 = 40.0;
const MARQUEE_PIXELS_PER_SECOND: f32 = 28.0;
const MARQUEE_PAUSE: Duration = Duration::from_secs(2);
const MARQUEE_FPS: f32 = 30.0;
const LINE_BREAKS: [char; 2] = ['\r', '\n'];
const LINE_BREAK_REPLACEMENT: &str = " ";

pub(super) fn render_marquee(
    id: &'static str,
    text: SharedString,
    font_size: Pixels,
    weight: FontWeight,
    state: PlaybackState,
) -> AnyElement {
    Marquee {
        id,
        text: single_line(text),
        font_size,
        weight,
        state,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct Marquee {
    id: &'static str,
    text: SharedString,
    font_size: Pixels,
    weight: FontWeight,
    state: PlaybackState,
}

impl Marquee {
    fn may_move(&self, window: &Window, cx: &App) -> bool {
        self.state == PlaybackState::Playing && !cx.reduce_motion() && window.is_window_active()
    }

    fn text_width(&self, window: &Window) -> Pixels {
        let run = TextRun {
            len: self.text.len(),
            font: Font {
                weight: self.weight,
                ..window.text_style().font()
            },
            color: window.text_style().color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window
            .text_system()
            .shape_line(self.text.clone(), self.font_size, &[run], None)
            .width
    }

    fn animation_key(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.text.hash(&mut hasher);
        hasher.finish()
    }
}

impl RenderOnce for Marquee {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let available = window.use_keyed_state(self.id, cx, |_, _| Pixels::ZERO);
        let width = *available.read(cx);
        let measure = canvas(
            move |bounds, _, cx| {
                available.update(cx, |width, cx| {
                    if *width != bounds.size.width {
                        *width = bounds.size.width;
                        cx.notify();
                    }
                });
            },
            |_, (), _, _| {},
        )
        .absolute()
        .size_full();
        let frame = div()
            .id(self.id)
            .test_support()
            .relative()
            .w_full()
            .overflow_hidden()
            .text_size(self.font_size)
            .font_weight(self.weight)
            .child(measure);

        let text_width = if self.may_move(window, cx) && width > Pixels::ZERO {
            self.text_width(window)
        } else {
            Pixels::ZERO
        };
        if text_width <= width {
            return frame.child(div().w_full().truncate().child(self.text));
        }

        let travel = f32::from(text_width) + MARQUEE_GAP;
        let total = MARQUEE_PAUSE + Duration::from_secs_f32(travel / MARQUEE_PIXELS_PER_SECOND);
        let pause_share = MARQUEE_PAUSE.as_secs_f32() / total.as_secs_f32();
        let animation_id = (self.id, self.animation_key());
        let strip = div()
            .flex()
            .flex_none()
            .whitespace_nowrap()
            .gap(px(MARQUEE_GAP))
            .child(div().flex_none().child(self.text.clone()))
            .child(div().flex_none().child(self.text))
            .with_animation(
                animation_id,
                Animation::new(total).repeat().with_max_fps(MARQUEE_FPS),
                move |strip, progress| {
                    let offset = marquee_offset(progress, pause_share, travel);
                    strip.relative().left(px(-offset))
                },
            );
        frame.flex().child(strip)
    }
}

fn single_line(text: SharedString) -> SharedString {
    if !text.contains(LINE_BREAKS) {
        return text;
    }
    SharedString::from(text.replace(LINE_BREAKS, LINE_BREAK_REPLACEMENT))
}

fn marquee_offset(progress: f32, pause_share: f32, travel: f32) -> f32 {
    if progress <= pause_share || pause_share >= 1.0 {
        return 0.0;
    }
    let moving = (progress - pause_share) / (1.0 - pause_share);
    travel * moving.clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;

    use std::sync::Arc;

    use gpui_kit::TestAppContext;
    use loom_domain::{PlaybackEvent, PlaybackState};

    use super::*;
    use crate::app_shell::player_bar::tests::{deliver, start_first_track_from};
    use crate::app_shell::test_support::{FakeConnector, FakeLibrary, Redraws};

    const PAUSE_SHARE: f32 = 0.25;
    const TRAVEL: f32 = 240.0;
    const HALF: f32 = 0.5;
    const TOLERANCE: f32 = 1e-3;
    const EARLY_PAUSE: f32 = 0.1;
    const MOST_SCROLL_REDRAWS: usize = 30;
    const BROKEN_TITLE: &str = "First line\nSecond line\r\nThird line";
    const JOINED_TITLE: &str = "First line Second line  Third line";

    fn player_bar_redraws(
        cx: &mut TestAppContext,
        library: FakeLibrary,
        state: PlaybackState,
    ) -> Option<usize> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let (opened, bar) = start_first_track_from(cx, connector)?;
        deliver(&opened, cx, vec![PlaybackEvent::StateChanged(state)]);
        let redraws = Redraws::default().watch(&bar, cx);
        redraws.in_a_second(cx, opened.window);
        Some(redraws.in_a_second(cx, opened.window))
    }

    #[gpui::test]
    fn a_long_title_scrolls_at_a_capped_frame_rate_while_playing(cx: &mut TestAppContext) {
        let measured =
            player_bar_redraws(cx, FakeLibrary::with_long_titles(), PlaybackState::Playing);

        assert!(
            measured.is_some_and(|measured| measured > 0 && measured <= MOST_SCROLL_REDRAWS),
            "{measured:?} redraws per second"
        );
    }

    #[gpui::test]
    fn a_long_title_rests_while_playback_is_paused(cx: &mut TestAppContext) {
        let measured =
            player_bar_redraws(cx, FakeLibrary::with_long_titles(), PlaybackState::Paused);

        assert_eq!(measured, Some(0), "{measured:?} redraws per second");
    }

    #[gpui::test]
    fn a_title_that_fits_never_redraws_the_player_bar(cx: &mut TestAppContext) {
        let measured = player_bar_redraws(cx, FakeLibrary::default(), PlaybackState::Playing);

        assert_eq!(measured, Some(0), "{measured:?} redraws per second");
    }

    #[test]
    fn line_breaks_in_a_title_become_spaces() {
        assert_eq!(single_line(SharedString::from(BROKEN_TITLE)), JOINED_TITLE);
    }

    #[test]
    fn stays_still_during_the_initial_pause() {
        assert!((marquee_offset(0.0, PAUSE_SHARE, TRAVEL)).abs() < f32::EPSILON);
        assert!((marquee_offset(EARLY_PAUSE, PAUSE_SHARE, TRAVEL)).abs() < f32::EPSILON);
        assert!((marquee_offset(PAUSE_SHARE, PAUSE_SHARE, TRAVEL)).abs() < f32::EPSILON);
    }

    #[test]
    fn scrolls_linearly_across_the_full_travel_after_the_pause() {
        let halfway_progress = PAUSE_SHARE + (1.0 - PAUSE_SHARE) * HALF;
        let halfway = marquee_offset(halfway_progress, PAUSE_SHARE, TRAVEL);
        let end = marquee_offset(1.0, PAUSE_SHARE, TRAVEL);

        assert!((halfway - TRAVEL * HALF).abs() < TOLERANCE);
        assert!((end - TRAVEL).abs() < TOLERANCE);
    }
}
