use rune::{Cursor, El, Spring, row, text};

use super::CommandPalette;
use super::entries::Filter;
use crate::ActiveTheme;
use crate::shell::Shell;
use crate::theme::gpui_text_style;
use crate::visual::hoverable_button;

const CHIPS_ID: &str = "palette-chips";
const CHIP_GAP: f32 = 6.0;
const CHIPS_PADDING_X: f32 = 10.0;
const CHIPS_PADDING_TOP: f32 = 4.0;
const CHIPS_PADDING_BOTTOM: f32 = 12.0;
const CHIP_HEIGHT: f32 = 30.0;
const CHIP_PADDING_X: f32 = 14.0;
const CHIP_SIZE: f32 = 13.0;
const CHIP_WEIGHT: f32 = 600.0;
const CHIP_RADIUS: f32 = CHIP_HEIGHT / 2.0;

fn chip(filter: Filter, selected: bool, theme: &ActiveTheme, scale: f32) -> El {
    let quiet = theme.panel_button_colors();
    let chosen = theme.button_colors();
    let (element, foreground) = if selected {
        (row().fill(chosen.base.into()), chosen.label)
    } else {
        (hoverable_button(row(), &quiet), quiet.label)
    };
    let element = if theme.palette.contrast.is_increased() && !selected {
        element
            .border_layout()
            .border(theme.quiet_edge_width(), theme.quiet_edge().into())
    } else {
        element
    };
    element
        .key(filter.chip_id())
        .h(CHIP_HEIGHT)
        .shrink_by(0.0)
        .px(CHIP_PADDING_X)
        .items_center()
        .radius(CHIP_RADIUS)
        .motion(Spring::NONE)
        .cursor(Cursor::Pointer)
        .focusable(false)
        .preserve_focus_on_press(true)
        .on_press(move |shell: &mut Shell, tx: &mut rune::Tx| {
            shell.set_palette_filter(filter, tx);
        })
        .child(
            text(filter.label())
                .motion(Spring::NONE)
                .font(gpui_text_style(CHIP_SIZE, CHIP_WEIGHT, scale))
                .color(foreground.into()),
        )
}

pub(super) fn render(palette_state: &CommandPalette, theme: &ActiveTheme, scale: f32) -> El {
    let found = palette_state.found();
    let chips = Filter::ALL
        .into_iter()
        .filter(|filter| filter.offered(found))
        .map(|filter| chip(filter, filter == palette_state.filter, theme, scale));
    row()
        .key(CHIPS_ID)
        .shrink_by(0.0)
        .gap(CHIP_GAP)
        .px(CHIPS_PADDING_X)
        .pt(CHIPS_PADDING_TOP)
        .pb(CHIPS_PADDING_BOTTOM)
        .children(chips)
}
