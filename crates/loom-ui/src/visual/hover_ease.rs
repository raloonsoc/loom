use std::time::Duration;

use rune::{Anim, AnimExt, Blend, Curve, Cx, El, Spring, Velocity};

use super::easing::EASE_OUT_QUINT;
use crate::Rgba;

const HOVER_EASE: Duration = Duration::from_millis(180);

pub(crate) fn hover_motion(reduced_motion: bool) -> Anim {
    if reduced_motion {
        Anim::INSTANT
    } else {
        Curve::tween(HOVER_EASE.as_secs_f32(), EASE_OUT_QUINT)
            .blend(Blend::Merge)
            .velocity(Velocity::Zero)
    }
}

#[must_use]
pub fn hover_surface<S: 'static>(element: El, color: Rgba, cx: &Cx<S>) -> El {
    let motion = hover_motion(cx.is_reduced_motion());
    element
        .motion(Spring::NONE)
        .fill(Rgba { a: 0.0, ..color }.into())
        .hover_fill(color.into())
        .hover_motion(motion, motion)
}
