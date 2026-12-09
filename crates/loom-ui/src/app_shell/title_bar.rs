mod window_frame;

use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::input::{Input, InputState};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, App, Context, Div, Entity, FontWeight, InteractiveElement, IntoElement,
    MouseButton, ParentElement, Rgba, SharedString, StatefulInteractiveElement, Styled,
    TestSupportExt, TitlebarOptions, Window, WindowOptions, div, point, px, svg,
};

use super::album_detail::FILTER_ID;
use super::immersive::Immersion;
use super::library::LibraryContent;
use super::player_bar::{NOW_PLAYING_LABEL, Sheet};
use super::settings::SettingsSection;
use super::sidebar::{LibraryView, SIDEBAR_WIDTH};
use super::{AppShell, Page, Screen};
use crate::assets::{IconName, LOGO_PATH};
use crate::theme::palette;
use crate::window_material::window_background;
use loom_domain::Settings;
use window_frame::{LEADING_INSET, drag_region, window_controls};

const APP_NAME: &str = "Loom";
const BREADCRUMB_SEPARATOR: &str = "/";
pub(super) const TITLE_BAR_ID: &str = "title-bar";
pub(super) const BREADCRUMB_ROOT_ID: &str = "title-bar-root";
pub(super) const BREADCRUMB_LEAF_ID: &str = "title-bar-leaf";
pub(super) const REFRESH_ID: &str = "title-bar-refresh";
const SETTINGS_ROOT: &str = "Settings";
const HOME_ROOT: &str = "Home";
pub(super) const BREADCRUMB_CAPTION_ID: &str = "title-bar-caption";
const CAPTION_SIZE: f32 = 11.0;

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
const FILTER_LABEL: &str = "Filter songs";
const FILTER_WIDTH: f32 = 220.0;
const FILTER_MARGIN_RIGHT: f32 = 16.0;
const FILTER_ICON_SIZE: f32 = 14.0;
const REFRESH_MARGIN_RIGHT: f32 = 8.0;

#[must_use]
pub fn shell_window_options(settings: &Settings) -> WindowOptions {
    WindowOptions {
        window_background: window_background(settings.window_material),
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
    pub(super) root: &'static str,
    pub(super) leaf: Option<SharedString>,
    pub(super) caption: Option<SharedString>,
}

impl AppShell {
    pub(super) fn breadcrumb(&self, cx: &Context<Self>) -> Option<Breadcrumb> {
        let Screen::Library { page, content, .. } = &self.screen else {
            return None;
        };
        let view = match page {
            Page::Library(view) => *view,
            Page::Settings(section) => {
                return Some(Breadcrumb {
                    root: SETTINGS_ROOT,
                    leaf: Some(section.label().into()),
                    caption: None,
                });
            }
        };
        let album = match content {
            LibraryContent::Ready(browser) if browser.sheet(cx) != Sheet::Closed => {
                Some(NOW_PLAYING_LABEL.into())
            }
            LibraryContent::Ready(browser) => match (&browser.album, &browser.artist) {
                (Some((page, _)), _) => page.read(cx).title(),
                (None, Some((page, _))) => page.read(cx).title(),
                (None, None) => browser.filtered.as_ref().map_or_else(
                    || {
                        browser
                            .playlist
                            .as_ref()
                            .and_then(|(page, _)| page.read(cx).title())
                    },
                    |(grid, _)| grid.read(cx).title(),
                ),
            },
            LibraryContent::Connecting | LibraryContent::Failed(_) => None,
        };
        let caption = match (view, content, &album) {
            (LibraryView::Home, LibraryContent::Ready(browser), None) => {
                Some(browser.home.read(cx).date_caption())
            }
            _ => None,
        };
        Some(Breadcrumb {
            root: match view {
                LibraryView::Home => HOME_ROOT,
                _ => view.label(),
            },
            leaf: album,
            caption,
        })
    }

    fn leave_breadcrumb_leaf(&mut self, cx: &mut Context<Self>) {
        if let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
            && browser.sheet(cx) == Sheet::Open
        {
            self.collapse_now_playing(cx);
            return;
        }
        match &self.screen {
            Screen::Library {
                page: Page::Settings(_),
                ..
            } => self.open_settings(SettingsSection::default(), cx),
            Screen::Library { .. } | Screen::Connect(_) => self.close_detail(cx),
        }
    }

    pub(super) fn render_title_bar(
        &self,
        window: &Window,
        immersion: Immersion,
        cx: &Context<Self>,
    ) -> impl IntoElement {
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
                .child(Self::render_brand(
                    immersion.chrome(palette(cx).sidebar_background),
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .items_center()
                        .bg(immersion.chrome(palette(cx).surface))
                        .child(Self::render_breadcrumb(breadcrumb, cx))
                        .child(Self::render_drag_space())
                        .when_some(self.album_filter(cx), |bar, filter| {
                            bar.child(Self::render_album_filter(&filter, cx))
                        })
                        .children(self.render_layout_toggle(cx))
                        .children(self.render_update_pill(cx))
                        .when(self.library_ready(), |bar| {
                            bar.child(Self::render_refresh_button(cx))
                        })
                        .child(Self::render_window_controls(window)),
                ),
            None => bar
                .bg(palette(cx).page_background)
                .child(Self::render_drag_space())
                .children(self.render_update_pill(cx))
                .child(Self::render_window_controls(window)),
        }
    }

    fn library_ready(&self) -> bool {
        matches!(
            self.screen,
            Screen::Library {
                page: Page::Library(_),
                content: LibraryContent::Ready(_),
                ..
            }
        )
    }

    fn render_refresh_button(cx: &Context<Self>) -> impl IntoElement {
        div().mr(px(REFRESH_MARGIN_RIGHT)).flex_none().child(
            Button::new(REFRESH_ID)
                .ghost()
                .icon(Icon::empty().path(IconName::Refresh.path()))
                .on_click(cx.listener(|shell, _, _, cx| shell.refresh_library(cx))),
        )
    }

    fn album_filter(&self, cx: &Context<Self>) -> Option<Entity<InputState>> {
        let Screen::Library {
            page: Page::Library(_),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        if browser.sheet(cx) != Sheet::Closed {
            return None;
        }
        let (page, _) = browser.album.as_ref()?;
        page.read(cx).filter().cloned()
    }

    fn render_album_filter(filter: &Entity<InputState>, cx: &App) -> impl IntoElement {
        div()
            .w(px(FILTER_WIDTH))
            .mr(px(FILTER_MARGIN_RIGHT))
            .flex_none()
            .child(
                Input::new(filter)
                    .id(FILTER_ID)
                    .aria_label(FILTER_LABEL)
                    .cleanable(true)
                    .prefix(
                        svg()
                            .path(IconName::Search.path())
                            .size(px(FILTER_ICON_SIZE))
                            .text_color(palette(cx).muted_text),
                    ),
            )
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

    fn render_brand(background: Rgba, cx: &App) -> impl IntoElement {
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .bg(background)
            .border_r_1()
            .border_color(palette(cx).border)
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
                            .text_color(palette(cx).text),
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
        let Breadcrumb {
            root,
            leaf,
            caption,
        } = breadcrumb;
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
                        leaf.is_some(),
                        |root| {
                            root.cursor_pointer()
                                .text_color(palette(cx).muted_text)
                                .hover(|style| style.text_color(palette(cx).text))
                        },
                        |root| root.text_color(palette(cx).text),
                    )
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(cx.listener(|shell, _, _, cx| shell.leave_breadcrumb_leaf(cx)))
                    .child(root),
            )
            .when_some(leaf, |breadcrumb, leaf| {
                breadcrumb
                    .child(
                        div()
                            .text_color(palette(cx).muted_text)
                            .child(BREADCRUMB_SEPARATOR),
                    )
                    .child(div().id(BREADCRUMB_LEAF_ID).test_support().child(leaf))
            })
            .when_some(caption, |breadcrumb, caption| {
                breadcrumb.child(
                    div()
                        .id(BREADCRUMB_CAPTION_ID)
                        .test_support()
                        .text_size(px(CAPTION_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(caption),
                )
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
                root: LibraryView::Albums.label(),
                leaf: Some(FIRST_ALBUM_TITLE.into()),
                caption: None,
            })
        );
        assert!(finds(cx, opened.window, BREADCRUMB_LEAF_ID));

        assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());

        assert_eq!(
            breadcrumb(&opened.shell, cx),
            Some(Breadcrumb {
                root: LibraryView::Albums.label(),
                leaf: None,
                caption: None,
            })
        );
        assert!(!finds(cx, opened.window, BREADCRUMB_LEAF_ID));
        assert!(opened.album_page(cx).is_none());
    }
}
