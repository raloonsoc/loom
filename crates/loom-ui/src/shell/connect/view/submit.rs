use rune::{Cursor, El, Spring, Tx, row, text};

use super::super::SUBMIT_BUTTON_ID;
use super::{CONNECTING_LABEL, SUBMIT_LABEL, Styles};
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::theme::FOCUS_RING_WIDTH;
use crate::visual::button_press;
use crate::visual::hoverable_button;
use crate::visual::spinner;

const BUTTON_HEIGHT: f32 = 40.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_RADIUS: f32 = BUTTON_HEIGHT / 2.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_LOADING_OPACITY: f32 = 0.8;
const SPINNER_SIZE: f32 = 16.0;

pub(super) fn submit_button(connecting: bool, theme: &ActiveTheme, styles: &Styles) -> El {
    let colors = theme.button_colors();
    let label = if connecting {
        CONNECTING_LABEL
    } else {
        SUBMIT_LABEL
    };
    let mut content = row().items_center().justify_center().gap(BUTTON_GAP);
    if connecting {
        content = content.child(spinner(SPINNER_SIZE, colors.label).key("connect-spinner"));
    }
    content = content.child(text(label).font(styles.button).color(colors.label.into()));
    let button = hoverable_button(row(), &colors)
        .key(SUBMIT_BUTTON_ID)
        .w_full()
        .h(BUTTON_HEIGHT)
        .px(BUTTON_PADDING_X)
        .items_center()
        .justify_center()
        .radius(BUTTON_RADIUS)
        .cursor(Cursor::Default)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .role("button")
        .label(label)
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .motion(Spring::NONE)
        .on_press(|shell: &mut Shell, _: &mut Tx| shell.submit_connect())
        .child(content);
    let button = button_press(button);
    if connecting && theme.palette.contrast.theme().is_none() {
        button.opacity(BUTTON_LOADING_OPACITY)
    } else {
        button
    }
}
