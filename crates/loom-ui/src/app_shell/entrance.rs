use std::time::Duration;

use gpui_kit::{
    Animation, AnimationExt, AnyElement, App, ElementId, IntoElement, Pixels, Styled,
    ease_out_quint, px,
};

pub(super) const ENTRANCE: Duration = Duration::from_millis(180);
pub(super) const MENU_RISE: Rise = Rise {
    duration: ENTRANCE,
    distance: 8.0,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Rise {
    pub(super) duration: Duration,
    pub(super) distance: f32,
}

pub(super) fn entrance<E: Styled + IntoElement + 'static>(
    key: impl Into<ElementId>,
    frame: E,
    rise: Rise,
    shift: fn(E, Pixels) -> E,
    cx: &App,
) -> AnyElement {
    if cx.reduce_motion() {
        return frame.into_any_element();
    }
    frame
        .with_animation(
            key,
            Animation::new(rise.duration).with_easing(ease_out_quint()),
            move |frame, progress| {
                shift(frame, px(rise.distance * (1.0 - progress))).opacity(progress)
            },
        )
        .into_any_element()
}
