use std::f32::consts::{PI, TAU};

use rune::{Beat, Cursor, El, Icon, LoopSpec, Sequence, Spring, Tx, icon, row, text};

use super::super::SUBMIT_BUTTON_ID;
use super::{CONNECTING_LABEL, FOCUS_RING_OPACITY, FOCUS_RING_WIDTH, SUBMIT_LABEL, Styles};
use crate::shell::Shell;
use crate::visual::easing::{EASE_IN_QUAD, EASE_OUT_QUAD};
use crate::{ActiveTheme, Rgba};

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_LOADING_OPACITY: f32 = 0.8;
const SPINNER_SIZE: f32 = 16.0;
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

pub(super) fn submit_button(connecting: bool, theme: &ActiveTheme, styles: &Styles) -> El {
    let colors = theme.button_colors();
    let label = if connecting {
        CONNECTING_LABEL
    } else {
        SUBMIT_LABEL
    };
    let ring = Rgba {
        a: FOCUS_RING_OPACITY,
        ..theme.input_colors().ring
    };
    let mut content = row().items_center().justify_center().gap(BUTTON_GAP);
    if connecting {
        content = content.child(
            icon(&SPINNER, SPINNER_SIZE)
                .key("connect-spinner")
                .color(colors.label.into())
                .looping(LoopSpec::sequence(Sequence::new(&SPINNER_TURN).repeating())),
        );
    }
    content = content.child(text(label).font(styles.button).color(colors.label.into()));
    let button = row()
        .key(SUBMIT_BUTTON_ID)
        .w_full()
        .h(BUTTON_HEIGHT)
        .px(BUTTON_PADDING_X)
        .items_center()
        .justify_center()
        .radius(BUTTON_RADIUS)
        .fill(colors.base.into())
        .cursor(Cursor::Default)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .role("button")
        .label(label)
        .hover_fill(colors.hover.into())
        .press_fill(colors.active.into())
        .focus_ring(FOCUS_RING_WIDTH, 0.0, ring.into())
        .motion(Spring::NONE)
        .on_press(|shell: &mut Shell, _: &mut Tx| shell.submit_connect())
        .child(content);
    if connecting {
        button.opacity(BUTTON_LOADING_OPACITY)
    } else {
        button
    }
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
