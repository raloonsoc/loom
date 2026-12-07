use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, Div, ElementId, IntoElement, Pixels, Styled,
    ease_out_quint, px,
};

pub(super) const ENTRANCE: Duration = Duration::from_millis(180);
const ENTRANCE_RISE: f32 = 8.0;

pub(super) fn entrance(
    key: impl Into<ElementId>,
    frame: Div,
    shift: fn(Div, Pixels) -> Div,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return frame.into_any_element();
    }
    frame
        .with_animation(
            key,
            Animation::new(ENTRANCE).with_easing(ease_out_quint()),
            move |frame, progress| {
                shift(frame, px(ENTRANCE_RISE * (1.0 - progress))).opacity(progress)
            },
        )
        .into_any_element()
}
