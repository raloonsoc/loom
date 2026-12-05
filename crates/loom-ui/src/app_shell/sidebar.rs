use gpui_kit::{
    Context, FontWeight, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, div, px, svg,
};

use gpui_kit::TestSupportExt;
use gpui_kit::prelude::FluentBuilder;

use super::{AppShell, Screen};
use crate::assets::{IconName, LOGO_PATH};
use crate::theme::palette;

const APP_NAME: &str = "Loom";
const LIBRARY_SECTION: &str = "Library";

pub(super) const SIDEBAR_WIDTH: f32 = 232.0;
const SIDEBAR_PADDING: f32 = 12.0;
const SECTION_GAP: f32 = 20.0;
const ENTRY_GAP: f32 = 2.0;
const ENTRY_HEIGHT: f32 = 30.0;
const ENTRY_PADDING_X: f32 = 8.0;
const ENTRY_RADIUS: f32 = 8.0;
const ENTRY_ICON_GAP: f32 = 10.0;
const ENTRY_ICON_SIZE: f32 = 16.0;
const ENTRY_TEXT_SIZE: f32 = 14.0;
const SECTION_LABEL_SIZE: f32 = 12.0;
const SECTION_LABEL_GAP: f32 = 6.0;
const LOGO_SIZE: f32 = 24.0;
const BRAND_TEXT_SIZE: f32 = 15.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LibraryView {
    #[default]
    Albums,
    Artists,
}

impl LibraryView {
    const ALL: [Self; 2] = [Self::Albums, Self::Artists];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Albums => "Albums",
            Self::Artists => "Artists",
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Albums => IconName::Album,
            Self::Artists => IconName::Artist,
        }
    }

    pub(super) const fn entry_id(self) -> &'static str {
        match self {
            Self::Albums => "sidebar-albums",
            Self::Artists => "sidebar-artists",
        }
    }
}

impl AppShell {
    pub(super) fn show_view(&mut self, view: LibraryView, cx: &mut Context<Self>) {
        let Screen::Library { view: active, .. } = &mut self.screen else {
            return;
        };
        *active = view;
        if view == LibraryView::Albums {
            self.close_album(cx);
        }
        cx.notify();
    }

    pub(super) fn render_sidebar(active: LibraryView, cx: &Context<Self>) -> impl IntoElement {
        div()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .p(px(SIDEBAR_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette::sidebar_background())
            .border_r_1()
            .border_color(palette::border())
            .child(Self::render_brand())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(ENTRY_GAP))
                    .child(
                        div()
                            .px(px(ENTRY_PADDING_X))
                            .pb(px(SECTION_LABEL_GAP))
                            .text_size(px(SECTION_LABEL_SIZE))
                            .text_color(palette::muted_text())
                            .child(LIBRARY_SECTION),
                    )
                    .children(
                        LibraryView::ALL
                            .into_iter()
                            .map(|view| Self::render_sidebar_entry(view, view == active, cx)),
                    ),
            )
    }

    fn render_brand() -> impl IntoElement {
        div()
            .h(px(ENTRY_HEIGHT))
            .px(px(ENTRY_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ENTRY_ICON_GAP))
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
            )
    }

    fn render_sidebar_entry(
        view: LibraryView,
        selected: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(view.entry_id())
            .test_support()
            .h(px(ENTRY_HEIGHT))
            .px(px(ENTRY_PADDING_X))
            .flex()
            .items_center()
            .gap(px(ENTRY_ICON_GAP))
            .rounded(px(ENTRY_RADIUS))
            .text_size(px(ENTRY_TEXT_SIZE))
            .cursor_pointer()
            .when_else(
                selected,
                |entry| entry.bg(palette::selected_background()),
                |entry| entry.hover(|entry| entry.bg(palette::hover_background())),
            )
            .on_click(cx.listener(move |shell, _, _, cx| shell.show_view(view, cx)))
            .child(
                svg()
                    .path(view.icon().path())
                    .size(px(ENTRY_ICON_SIZE))
                    .text_color(palette::text()),
            )
            .child(view.label())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};

    use super::*;
    use crate::app_shell::test_support::{open_shell, saved_server};
    use crate::keymap::{SHOW_ALBUMS_KEYS, SHOW_ARTISTS_KEYS};

    enum Navigation {
        Click(LibraryView),
        Press(&'static str),
    }

    fn open_library(cx: &mut TestAppContext) -> Option<(AnyWindowHandle, Entity<AppShell>)> {
        let server = saved_server().ok()?;
        open_shell(cx, Arc::default(), Some(server)).ok()
    }

    fn navigate(
        cx: &mut TestAppContext,
        window: AnyWindowHandle,
        shell: &Entity<AppShell>,
        navigation: &Navigation,
    ) -> Option<LibraryView> {
        cx.update_window(window, |_, window, cx| match navigation {
            Navigation::Click(view) => window.click(view.entry_id(), cx),
            Navigation::Press(keys) => window.press(keys, cx),
        })
        .ok()?;
        cx.read(|cx| match shell.read(cx).screen {
            Screen::Library { view, .. } => Some(view),
            Screen::Connect(_) => None,
        })
    }

    #[gpui::test]
    fn opens_the_albums_view_by_default(cx: &mut TestAppContext) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((_window, shell)) = opened else {
            return;
        };

        let view = cx.read(|cx| match shell.read(cx).screen {
            Screen::Library { view, .. } => Some(view),
            Screen::Connect(_) => None,
        });

        assert_eq!(view, Some(LibraryView::Albums));
    }

    #[gpui::test]
    fn clicking_an_entry_and_pressing_its_shortcut_switch_to_the_same_view(
        cx: &mut TestAppContext,
    ) {
        let opened = open_library(cx);
        assert!(opened.is_some(), "the library opens");
        let Some((window, shell)) = opened else {
            return;
        };

        for (view, keys, away_keys) in [
            (LibraryView::Artists, SHOW_ARTISTS_KEYS, SHOW_ALBUMS_KEYS),
            (LibraryView::Albums, SHOW_ALBUMS_KEYS, SHOW_ARTISTS_KEYS),
        ] {
            navigate(cx, window, &shell, &Navigation::Press(away_keys));
            let clicked = navigate(cx, window, &shell, &Navigation::Click(view));
            navigate(cx, window, &shell, &Navigation::Press(away_keys));
            let pressed = navigate(cx, window, &shell, &Navigation::Press(keys));

            assert_eq!(clicked, Some(view), "clicking {} opens it", view.label());
            assert_eq!(pressed, clicked, "{keys} opens the same view as its entry");
        }
    }
}
