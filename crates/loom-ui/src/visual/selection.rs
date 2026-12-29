use rune::El;

use crate::Palette;

const SELECTION_BORDER: f32 = 1.0;

pub(crate) fn outline_selected(element: El, palette: &Palette) -> El {
    if palette.contrast.is_increased() {
        element.border(SELECTION_BORDER, palette.text.into())
    } else {
        element
    }
}
