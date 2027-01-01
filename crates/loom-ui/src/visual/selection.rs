use rune::{Color, El};

use crate::{ButtonColors, ContrastLevel, Palette, Rgba};

const SELECTION_BORDER: f32 = 1.0;
const THEME_SELECTION_BORDER: f32 = 2.0;
const HOVER_BORDER: f32 = 1.0;
const CARD_BORDER: f32 = 1.0;

pub(crate) fn outline_selected(element: El, palette: &Palette) -> El {
    match palette.contrast {
        ContrastLevel::Standard => element,
        ContrastLevel::Increased => element.border(SELECTION_BORDER, palette.text.into()),
        ContrastLevel::Theme(theme) => {
            element.border(THEME_SELECTION_BORDER, theme.highlight.into())
        }
    }
}

pub(crate) fn card_surface(element: El, radius: f32, palette: &Palette) -> El {
    let card = element.radius(radius).fill(palette.card_fill().into());
    if palette.contrast.is_increased() {
        card.border_layout()
            .border(CARD_BORDER, palette.border.into())
    } else {
        card
    }
}

pub(crate) fn hoverable(element: El, palette: &Palette) -> El {
    outline_hovered(element, palette).hover_fill(palette.hover_background.into())
}

pub(crate) fn outline_hovered(element: El, palette: &Palette) -> El {
    outline_hovered_with(
        element,
        palette.contrast.theme().map(|theme| theme.highlight),
    )
}

pub(crate) fn hoverable_button(element: El, colors: &ButtonColors) -> El {
    outline_hovered_with(element, colors.hover_edge)
        .fill(colors.base.into())
        .hover_fill(colors.hover.into())
        .press_fill(colors.active.into())
}

fn outline_hovered_with(element: El, edge: Option<Rgba>) -> El {
    match edge {
        Some(edge) => element
            .border(HOVER_BORDER, Color::TRANSPARENT)
            .hover_border(edge.into()),
        None => element,
    }
}
