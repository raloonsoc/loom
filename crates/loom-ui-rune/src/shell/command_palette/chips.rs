use rune::{Cursor, El, Spring, row, text};

use super::CommandPalette;
use super::entries::Filter;
use crate::shell::Shell;
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, Palette};

const CHIPS_ID: &str = "palette-chips";
const CHIP_GAP: f32 = 6.0;
const CHIPS_PADDING_X: f32 = 6.0;
const CHIPS_PADDING_Y: f32 = 6.0;
const CHIP_HEIGHT: f32 = 24.0;
const CHIP_PADDING_X: f32 = 10.0;
const CHIP_SIZE: f32 = 12.0;
const CHIP_WEIGHT: f32 = 400.0;
const CHIP_BORDER: f32 = 1.0;
const CHIP_RADIUS: f32 = CHIP_HEIGHT / 2.0;

fn chip(filter: Filter, selected: bool, palette: &Palette, scale: f32) -> El {
    let border = if selected {
        palette.accent
    } else {
        palette.border
    };
    let foreground = if selected {
        palette.on_accent
    } else {
        palette.muted_text
    };
    let mut element = row()
        .key(filter.chip_id())
        .h(CHIP_HEIGHT)
        .shrink_by(0.0)
        .px(CHIP_PADDING_X)
        .items_center()
        .radius(CHIP_RADIUS)
        .border_layout()
        .border(CHIP_BORDER, border.into())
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
        );
    if selected {
        element = element.fill(palette.accent.into());
    } else {
        element = element.hover_fill(palette.hover_background.into());
    }
    element
}

pub(super) fn render(palette_state: &CommandPalette, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let found = palette_state.found();
    let chips = Filter::ALL
        .into_iter()
        .filter(|filter| filter.offered(found))
        .map(|filter| chip(filter, filter == palette_state.filter, palette, scale));
    row()
        .key(CHIPS_ID)
        .shrink_by(0.0)
        .gap(CHIP_GAP)
        .px(CHIPS_PADDING_X)
        .py(CHIPS_PADDING_Y)
        .children(chips)
}
