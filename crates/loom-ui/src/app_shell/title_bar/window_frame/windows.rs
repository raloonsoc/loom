use gpui_kit::{AnyElement, Div, InteractiveElement, IntoElement, Window, WindowControlArea};

use super::traffic_lights::{self, WindowButton};

pub(in crate::app_shell::title_bar) const LEADING_INSET: f32 = 0.0;

pub(in crate::app_shell::title_bar) fn window_controls(window: &Window) -> AnyElement {
    traffic_lights::render(window, |light, button| {
        light.window_control_area(match button {
            WindowButton::Close => WindowControlArea::Close,
            WindowButton::Minimize => WindowControlArea::Min,
            WindowButton::Maximize => WindowControlArea::Max,
        })
    })
    .into_any_element()
}

pub(in crate::app_shell::title_bar) fn drag_region(region: Div) -> Div {
    region.window_control_area(WindowControlArea::Drag)
}
