use std::time::Duration;

use rune::{Anim, AnimExt, Blend, Curve, Velocity};

use super::easing::EASE_OUT_QUINT;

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
