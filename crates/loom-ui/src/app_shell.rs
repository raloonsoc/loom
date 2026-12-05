use gpui_kit::{Context, IntoElement, Render, Styled, Window, div};

use crate::UI_FONT_FAMILY;

#[derive(Default)]
pub struct AppShell;

impl AppShell {
    #[must_use]
    pub const fn new() -> Self {
        Self
    }
}

impl Render for AppShell {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().font_family(UI_FONT_FAMILY).size_full()
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext, WindowOptions};

    use super::*;

    #[gpui::test]
    fn opens_a_window_with_the_app_shell(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let rendered = cx
            .update(|cx| {
                gpui_kit::open_window(WindowOptions::default(), cx, |_window, cx| {
                    cx.new(|_cx| AppShell::new())
                })
            })
            .and_then(|(window, _shell)| {
                cx.update_window(window, |_, window, cx| window.render_frame(cx))
            });
        assert!(
            rendered.is_ok(),
            "the app shell opens and renders in a window"
        );
    }
}
