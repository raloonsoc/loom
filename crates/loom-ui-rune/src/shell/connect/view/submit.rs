use rune::{Cursor, El, Icon, LoopSpec, Spring, Tx, icon, row, text};

use super::super::SUBMIT_BUTTON_ID;
use super::{CONNECTING_LABEL, FOCUS_RING_OPACITY, FOCUS_RING_WIDTH, SUBMIT_LABEL, Styles};
use crate::shell::Shell;
use crate::{ActiveTheme, Rgba};

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_LOADING_OPACITY: f32 = 0.8;
const SPINNER_SIZE: f32 = 16.0;
const SPINNER_PERIOD_SECONDS: f64 = 0.8;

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
                .looping(LoopSpec::rotation(SPINNER_PERIOD_SECONDS)),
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
