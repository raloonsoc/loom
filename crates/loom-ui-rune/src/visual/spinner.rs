use std::f32::consts::{PI, TAU};

use rune::{Beat, El, Icon, LoopSpec, Sequence, icon};

use super::easing::{EASE_IN_QUAD, EASE_OUT_QUAD};
use crate::theme::Rgba;

const SPINNER_PERIOD_SECONDS: f64 = 0.8;
const SPINNER_TURN: [Beat; 3] = [
    Beat::new(0.0),
    Beat::new(SPINNER_PERIOD_SECONDS / 2.0)
        .rotate(PI)
        .easing(EASE_IN_QUAD),
    Beat::new(SPINNER_PERIOD_SECONDS)
        .rotate(TAU)
        .easing(EASE_OUT_QUAD),
];

static SPINNER: Icon = Icon::svg(
    "loader.svg",
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2v4"/><path d="m16.2 7.8 2.9-2.9"/><path d="M18 12h4"/><path d="m16.2 16.2 2.9 2.9"/><path d="M12 18v4"/><path d="m4.9 19.1 2.9-2.9"/><path d="M2 12h4"/><path d="m4.9 4.9 2.9 2.9"/></svg>"#,
);

pub(crate) fn spinner(size: f32, color: Rgba) -> El {
    icon(&SPINNER, size)
        .color(color.into())
        .looping(LoopSpec::sequence(Sequence::new(&SPINNER_TURN).repeating()))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLES: u16 = 1_000;
    const MAX_ERROR: f32 = 0.000_1;

    fn gpui_ease_in_out(delta: f32) -> f32 {
        if delta < 0.5 {
            2.0 * delta * delta
        } else {
            let rest = -2.0 * delta + 2.0;
            1.0 - rest * rest / 2.0
        }
    }

    fn turn_at(delta: f32) -> f32 {
        let [start, middle, end] = SPINNER_TURN;
        let (from, to, progress) = if delta < 0.5 {
            (start, middle, delta * 2.0)
        } else {
            (middle, end, delta * 2.0 - 1.0)
        };
        (from.rotate + (to.rotate - from.rotate) * to.easing.eval(progress)) / TAU
    }

    #[test]
    fn the_spinner_speeds_up_and_slows_down_on_every_turn_like_gpui() {
        let error = (0..=SAMPLES)
            .map(|index| {
                let delta = f32::from(index) / f32::from(SAMPLES);
                (turn_at(delta) - gpui_ease_in_out(delta)).abs()
            })
            .fold(0.0, f32::max);
        assert!(error < MAX_ERROR, "{error}");
    }
}
