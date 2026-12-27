use rune::El;

const BUTTON_PRESS_SCALE: f32 = 0.96;
const SURFACE_PRESS_SCALE: f32 = 0.98;

pub(crate) fn button_press(button: El) -> El {
    button.press_scale(BUTTON_PRESS_SCALE)
}

pub(crate) fn surface_press(surface: El) -> El {
    surface.press_scale(SURFACE_PRESS_SCALE)
}
