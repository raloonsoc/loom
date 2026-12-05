use gpui_kit::{
    AnyElement, Div, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Window, div,
};

pub(in crate::app_shell::title_bar) const LEADING_INSET: f32 = 68.0;
const DOUBLE_CLICK: usize = 2;

pub(in crate::app_shell::title_bar) fn window_controls(_window: &Window) -> AnyElement {
    div().into_any_element()
}

pub(in crate::app_shell::title_bar) fn drag_region(region: Div) -> Div {
    region.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
        if event.click_count == DOUBLE_CLICK {
            window.titlebar_double_click();
        } else {
            window.start_window_move();
        }
    })
}
