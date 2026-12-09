use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Font, FontWeight, IntoElement, ParentElement, Pixels,
    RenderOnce, SharedString, Styled, TextRun, Window, div, px,
};

const MARQUEE_GAP: f32 = 40.0;
const MARQUEE_SPEED: f32 = 28.0;
const MARQUEE_PAUSE_SECS: f32 = 2.0;

pub(super) fn render_marquee(
    id: &'static str,
    text: SharedString,
    font_size: Pixels,
    weight: FontWeight,
    max_width: Pixels,
) -> AnyElement {
    Marquee {
        id,
        text,
        font_size,
        weight,
        max_width,
    }
    .into_any_element()
}

#[derive(IntoElement)]
struct Marquee {
    id: &'static str,
    text: SharedString,
    font_size: Pixels,
    weight: FontWeight,
    max_width: Pixels,
}

impl RenderOnce for Marquee {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let base_font = window.text_style().font();
        let font = Font {
            weight: self.weight,
            ..base_font
        };
        let run = TextRun {
            len: self.text.len(),
            font,
            color: window.text_style().color,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let text_width = window
            .text_system()
            .shape_line(self.text.clone(), self.font_size, &[run], None)
            .width;

        if text_width <= self.max_width || cx.reduce_motion() || !window.is_window_active() {
            return div()
                .w(self.max_width)
                .text_size(self.font_size)
                .font_weight(self.weight)
                .truncate()
                .child(self.text)
                .into_any_element();
        }

        let travel = f32::from(text_width) + MARQUEE_GAP;
        let total_secs = MARQUEE_PAUSE_SECS + travel / MARQUEE_SPEED;
        let pause_share = MARQUEE_PAUSE_SECS / total_secs;
        let animation_id = SharedString::from(format!("{}-{}", self.id, self.text));
        let strip = div()
            .flex()
            .flex_none()
            .whitespace_nowrap()
            .gap(px(MARQUEE_GAP))
            .text_size(self.font_size)
            .font_weight(self.weight)
            .child(div().flex_none().child(self.text.clone()))
            .child(div().flex_none().child(self.text))
            .with_animation(
                animation_id,
                Animation::new(Duration::from_secs_f32(total_secs)).repeat(),
                move |strip, progress| {
                    let offset = marquee_offset(progress, pause_share, travel);
                    strip.relative().left(px(-offset))
                },
            );

        div()
            .w(self.max_width)
            .overflow_hidden()
            .flex()
            .child(strip)
            .into_any_element()
    }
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
    use super::marquee_offset;

    const PAUSE_SHARE: f32 = 0.25;
    const TRAVEL: f32 = 240.0;
    const HALF: f32 = 0.5;
    const TOLERANCE: f32 = 1e-3;
    const EARLY_PAUSE: f32 = 0.1;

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
