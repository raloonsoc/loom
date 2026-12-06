use gpui_kit::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent,
    StatefulInteractiveElement, Window,
};

use crate::keymap::CloseWindow;

use super::traffic_lights::{self, WindowButton};

pub(in crate::app_shell::title_bar) const LEADING_INSET: f32 = 0.0;
const DOUBLE_CLICK: usize = 2;

pub(in crate::app_shell::title_bar) fn window_controls(window: &Window) -> AnyElement {
    traffic_lights::render(window, |light, button| {
        light.on_click(move |_, window, cx| {
            cx.stop_propagation();
            match button {
                WindowButton::Close => window.dispatch_action(Box::new(CloseWindow), cx),
                WindowButton::Minimize => window.minimize_window(),
                WindowButton::Maximize => window.zoom_window(),
            }
        })
    })
    .into_any_element()
}

pub(in crate::app_shell::title_bar) fn drag_region(region: Div) -> Div {
    region.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
        if event.click_count == DOUBLE_CLICK {
            window.zoom_window();
        } else {
            window.start_window_move();
        }
    })
}
