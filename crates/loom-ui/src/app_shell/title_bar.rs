mod window_frame;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, StatefulInteractiveElement, Styled, TestSupportExt,
    TitlebarOptions, Window, WindowOptions, div, point, px, svg,
};

use super::library::LibraryContent;
use super::sidebar::{LibraryView, SIDEBAR_WIDTH};
use super::{AppShell, Screen};
use crate::assets::LOGO_PATH;
use crate::theme::palette;
use window_frame::{LEADING_INSET, drag_region, window_controls};

const APP_NAME: &str = "Loom";
const BREADCRUMB_SEPARATOR: &str = "/";
const TITLE_BAR_ID: &str = "title-bar";
pub(super) const BREADCRUMB_ROOT_ID: &str = "title-bar-root";
pub(super) const BREADCRUMB_ALBUM_ID: &str = "title-bar-album";

const TITLE_BAR_HEIGHT: f32 = 52.0;
const TRAFFIC_LIGHT_X: f32 = 16.0;
const TRAFFIC_LIGHT_Y: f32 = 20.0;
const BRAND_PADDING_LEFT: f32 = 20.0;
const CONTROLS_PADDING_RIGHT: f32 = 16.0;
const BRAND_GAP: f32 = 10.0;
const LOGO_SIZE: f32 = 24.0;
const BRAND_TEXT_SIZE: f32 = 15.0;
const BREADCRUMB_PADDING_X: f32 = 24.0;
const BREADCRUMB_GAP: f32 = 8.0;
const BREADCRUMB_SIZE: f32 = 14.0;

#[must_use]
pub fn shell_window_options() -> WindowOptions {
    WindowOptions {
        titlebar: Some(TitlebarOptions {
            title: Some(APP_NAME.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(px(TRAFFIC_LIGHT_X), px(TRAFFIC_LIGHT_Y))),
        }),
        app_owns_titlebar_drag: true,
        ..WindowOptions::default()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Breadcrumb {
    pub(super) root: LibraryView,
    pub(super) album: Option<SharedString>,
}

impl AppShell {
    pub(super) fn breadcrumb(&self, cx: &Context<Self>) -> Option<Breadcrumb> {
        let Screen::Library { view, content, .. } = &self.screen else {
            return None;
        };
        let album = match content {
            LibraryContent::Ready(browser) => browser
                .album
                .as_ref()
                .and_then(|(page, _)| page.read(cx).title()),
            LibraryContent::Connecting | LibraryContent::Failed(_) => None,
        };
        Some(Breadcrumb { root: *view, album })
    }

    pub(super) fn render_title_bar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement {
        let bar = div()
            .id(TITLE_BAR_ID)
            .test_support()
            .flex_none()
            .w_full()
            .h(px(TITLE_BAR_HEIGHT))
            .flex()
            .items_center();
        match self.breadcrumb(cx) {
            Some(breadcrumb) => bar
                .bg(palette::surface())
                .child(Self::render_brand())
                .child(Self::render_breadcrumb(breadcrumb, cx))
                .child(Self::render_drag_space())
                .child(Self::render_window_controls(window)),
            None => bar
                .bg(palette::page_background())
                .child(Self::render_drag_space())
                .child(Self::render_window_controls(window)),
        }
    }

    fn render_window_controls(window: &Window) -> impl IntoElement {
        div()
            .h_full()
            .flex_none()
            .pr(px(CONTROLS_PADDING_RIGHT))
            .flex()
            .items_center()
            .child(window_controls(window))
    }

    fn render_drag_space() -> Div {
        drag_region(div().flex_1().h_full())
    }

    fn render_brand() -> impl IntoElement {
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .bg(palette::sidebar_background())
            .border_r_1()
            .border_color(palette::border())
            .child(
                drag_region(div())
                    .flex_1()
                    .h_full()
                    .pl(px(LEADING_INSET + BRAND_PADDING_LEFT))
                    .flex()
                    .items_center()
                    .gap(px(BRAND_GAP))
                    .child(
                        svg()
                            .path(LOGO_PATH)
                            .size(px(LOGO_SIZE))
                            .text_color(palette::text()),
                    )
                    .child(
                        div()
                            .text_size(px(BRAND_TEXT_SIZE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(APP_NAME),
                    ),
            )
    }

    fn render_breadcrumb(breadcrumb: Breadcrumb, cx: &Context<Self>) -> AnyElement {
        let Breadcrumb { root, album } = breadcrumb;
        div()
            .h_full()
            .flex_none()
            .px(px(BREADCRUMB_PADDING_X))
            .flex()
            .items_center()
            .gap(px(BREADCRUMB_GAP))
            .text_size(px(BREADCRUMB_SIZE))
            .child(
                div()
                    .id(BREADCRUMB_ROOT_ID)
                    .test_support()
                    .when_else(
                        album.is_some(),
                        |root| {
                            root.cursor_pointer()
                                .text_color(palette::muted_text())
                                .hover(|style| style.text_color(palette::text()))
                        },
                        |root| root.text_color(palette::text()),
                    )
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(|shell, _, _, cx| shell.close_album(cx)))
                    .child(root.label()),
            )
            .when_some(album, |breadcrumb, album| {
                breadcrumb
                    .child(
                        div()
                            .text_color(palette::muted_text())
                            .child(BREADCRUMB_SEPARATOR),
                    )
                    .child(div().id(BREADCRUMB_ALBUM_ID).test_support().child(album))
            })
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};

    use super::*;
    use crate::app_shell::test_support::{FIRST_ALBUM_TITLE, click, open_first_album, open_shell};

    fn breadcrumb(shell: &Entity<AppShell>, cx: &mut TestAppContext) -> Option<Breadcrumb> {
        cx.update(|cx| shell.update(cx, |shell, cx| shell.breadcrumb(cx)))
    }

    fn finds(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) -> bool {
        cx.update_window(window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(id).is_some()
        })
        .unwrap_or(false)
    }

    #[gpui::test]
    fn the_title_bar_is_drawn_on_every_screen(cx: &mut TestAppContext) {
        let connect = open_shell(cx, Arc::default(), None);
        assert!(connect.is_ok(), "the connect screen opens");
        let Ok((connect_window, _)) = connect else {
            return;
        };
        let library = open_first_album(cx);
        assert!(library.is_some(), "the library opens");
        let Some(library) = library else { return };

        assert!(finds(cx, connect_window, TITLE_BAR_ID));
        assert!(finds(cx, library.window, TITLE_BAR_ID));
    }

    #[cfg(not(target_os = "macos"))]
    #[gpui::test]
    fn draws_the_three_traffic_lights_where_the_system_does_not(cx: &mut TestAppContext) {
        let opened = open_shell(cx, Arc::default(), None);
        assert!(opened.is_ok(), "the connect screen opens");
        let Ok((window, _)) = opened else { return };

        for button in window_frame::WindowButton::ALL {
            assert!(finds(cx, window, button.id()), "{} is drawn", button.id());
        }
    }

    #[gpui::test]
    fn the_title_bar_names_the_open_album_and_returns_to_the_grid(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };

        assert_eq!(
            breadcrumb(&opened.shell, cx),
            Some(Breadcrumb {
                root: LibraryView::Albums,
                album: Some(FIRST_ALBUM_TITLE.into()),
            })
        );
        assert!(finds(cx, opened.window, BREADCRUMB_ALBUM_ID));

        assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());

        assert_eq!(
            breadcrumb(&opened.shell, cx),
            Some(Breadcrumb {
                root: LibraryView::Albums,
                album: None,
            })
        );
        assert!(!finds(cx, opened.window, BREADCRUMB_ALBUM_ID));
        assert!(opened.album_page(cx).is_none());
    }
}
