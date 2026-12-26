use std::time::Duration;

use rune::{Anim, AnimExt, Blend, Curve, Cx, El, Spring, Velocity};

use super::easing::EASE_OUT_QUINT;
use crate::Rgba;

const HOVER_EASE: Duration = Duration::from_millis(180);
const CARD_HOVER_ALPHA: f32 = 0.09;

fn hover_motion<S: 'static>(cx: &Cx<S>) -> Anim {
    if cx.is_reduced_motion() {
        Anim::INSTANT
    } else {
        Curve::tween(HOVER_EASE.as_secs_f32(), EASE_OUT_QUINT)
            .blend(Blend::Merge)
            .velocity(Velocity::Zero)
    }
}

#[must_use]
pub fn hover_surface<S: 'static>(element: El, color: Rgba, cx: &Cx<S>) -> El {
    let motion = hover_motion(cx);
    element
        .motion(Spring::NONE)
        .fill(Rgba { a: 0.0, ..color }.into())
        .hover_fill(color.into())
        .hover_motion(motion, motion)
}

#[must_use]
pub fn hover_card<S: 'static>(
    element: El,
    border_width: f32,
    tint: Rgba,
    edge: Rgba,
    cx: &Cx<S>,
) -> El {
    hover_surface(
        element,
        Rgba {
            a: CARD_HOVER_ALPHA,
            ..tint
        },
        cx,
    )
    .border_layout()
    .border(border_width, Rgba { a: 0.0, ..edge }.into())
    .hover_border(edge.into())
}
