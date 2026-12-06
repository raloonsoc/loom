use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Div, InteractiveElement, IntoElement, ParentElement, Rgba, Stateful, Styled, TestSupportExt,
    Window, div, px, rgb, rgba,
};

const GROUP: &str = "traffic-lights";
const LIGHT_SIZE: f32 = 12.0;
const LIGHT_GAP: f32 = 8.0;
const GLYPH_SIZE: f32 = 10.0;
const CLOSE_COLOR: u32 = 0x00ff_5f57;
const MINIMIZE_COLOR: u32 = 0x00fe_bc2e;
const MAXIMIZE_COLOR: u32 = 0x0028_c840;
const INACTIVE_COLOR: u32 = 0x9999_9966;
const BORDER_COLOR: u32 = 0x0000_001f;
const GLYPH_COLOR: u32 = 0x0000_0099;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell::title_bar) enum WindowButton {
    Close,
    Minimize,
    Maximize,
}

impl WindowButton {
    pub(in crate::app_shell::title_bar) const ALL: [Self; 3] =
        [Self::Minimize, Self::Maximize, Self::Close];

    pub(in crate::app_shell::title_bar) const fn id(self) -> &'static str {
        match self {
            Self::Close => "window-close",
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Close => "×",
            Self::Minimize => "−",
            Self::Maximize => "+",
        }
    }

    fn color(self) -> Rgba {
        rgb(match self {
            Self::Close => CLOSE_COLOR,
            Self::Minimize => MINIMIZE_COLOR,
            Self::Maximize => MAXIMIZE_COLOR,
        })
    }
}

pub(super) fn render(
    window: &Window,
    attach: impl Fn(Stateful<Div>, WindowButton) -> Stateful<Div>,
) -> impl IntoElement {
    let active = window.is_window_active();
    div()
        .group(GROUP)
        .flex()
        .items_center()
        .gap(px(LIGHT_GAP))
        .children(WindowButton::ALL.map(|button| {
            attach(div().id(button.id()), button)
                .test_support()
                .size(px(LIGHT_SIZE))
                .rounded_full()
                .flex()
                .items_center()
                .justify_center()
                .border_1()
                .border_color(rgba(BORDER_COLOR))
                .when_else(
                    active,
                    |light| light.bg(button.color()),
                    |light| light.bg(rgba(INACTIVE_COLOR)),
                )
                .child(
                    div()
                        .invisible()
                        .text_size(px(GLYPH_SIZE))
                        .line_height(px(LIGHT_SIZE))
                        .text_color(rgba(GLYPH_COLOR))
                        .group_hover(GROUP, gpui_kit::StyleRefinement::visible)
                        .child(button.glyph()),
                )
        }))
}
