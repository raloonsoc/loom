use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, TestSupportExt, div, px, svg,
};
use loom_domain::AlbumLayout;

use super::album_grid::AlbumGrid;
use super::library::LibraryContent;
use super::player_bar::Sheet;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::assets::IconName;
use crate::theme::palette;

pub(super) const GRID_LAYOUT_ID: &str = "album-layout-grid";
pub(super) const LIST_LAYOUT_ID: &str = "album-layout-list";
const TOGGLE_GAP: f32 = 4.0;
const TOGGLE_MARGIN_RIGHT: f32 = 8.0;
const BUTTON_SIZE: f32 = 32.0;
const BUTTON_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;

impl AppShell {
    fn shown_album_grid(&self, cx: &Context<Self>) -> Option<&Entity<AlbumGrid>> {
        let Screen::Library {
            page: Page::Library(LibraryView::Albums),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        let detail_open = browser.album.is_some() || browser.artist.is_some();
        let sheet_open = browser.sheet(cx) != Sheet::Closed;
        (!detail_open && !sheet_open).then_some(&browser.grid)
    }

    fn set_album_layout(&mut self, layout: AlbumLayout, cx: &mut Context<Self>) {
        let Some(grid) = self.shown_album_grid(cx).cloned() else {
            return;
        };
        grid.update(cx, |grid, cx| grid.set_layout(layout, cx));
        self.change_settings(|settings| settings.album_layout = layout, cx);
    }

    pub(super) fn render_layout_toggle(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let current = self.shown_album_grid(cx)?.read(cx).layout;
        let button = |id: &'static str, icon: IconName, layout: AlbumLayout| {
            let active = current == layout;
            div()
                .id(id)
                .test_support()
                .size(px(BUTTON_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(BUTTON_RADIUS))
                .border_1()
                .border_color(palette(cx).border)
                .cursor_pointer()
                .when(active, |button| button.bg(palette(cx).hover_background))
                .hover(|style| style.bg(palette(cx).hover_background))
                .on_click(cx.listener(move |shell, _, _, cx| shell.set_album_layout(layout, cx)))
                .child(
                    svg()
                        .path(icon.path())
                        .size(px(ICON_SIZE))
                        .text_color(if active {
                            palette(cx).text
                        } else {
                            palette(cx).muted_text
                        }),
                )
        };
        Some(
            div()
                .flex()
                .flex_none()
                .gap(px(TOGGLE_GAP))
                .mr(px(TOGGLE_MARGIN_RIGHT))
                .child(button(
                    GRID_LAYOUT_ID,
                    IconName::GridView,
                    AlbumLayout::Grid,
                ))
                .child(button(
                    LIST_LAYOUT_ID,
                    IconName::ListView,
                    AlbumLayout::List,
                )),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, ElementId, Entity, TestAppContext};
    use loom_domain::{AlbumLayout, Settings, StartView};

    use super::{GRID_LAYOUT_ID, LIST_LAYOUT_ID};
    use crate::app_shell::action_menu::MenuTarget;
    use crate::app_shell::album_grid::{album_row_id, card_id};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{
        FIRST_ALBUM_TITLE, FakeConnector, MemorySettings, click, open_shell_with, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};
    use crate::settings_store::SettingsStore;

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        settings: Arc<MemorySettings>,
    }

    impl Opened {
        fn shows(&self, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
            let id = id.into();
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(id).is_some()
            })
            .unwrap_or(false)
        }

        fn opened_album(&self, cx: &TestAppContext) -> bool {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => browser.album.is_some(),
                Screen::Library { .. } | Screen::Connect(_) => false,
            })
        }

        fn menu_album(&self, cx: &TestAppContext) -> Option<String> {
            let menu = cx.read(|cx| self.shell.read(cx).action_menu())?;
            cx.read(|cx| match menu.read(cx).target() {
                Some(MenuTarget::Album(album)) => Some(album.name.clone()),
                Some(MenuTarget::Track { .. }) | None => None,
            })
        }
    }

    fn open_library(cx: &mut TestAppContext, saved: Option<Settings>) -> Option<Opened> {
        let settings = Arc::new(MemorySettings::default());
        if let Some(saved) = saved {
            settings.save(&saved).ok()?;
        }
        let server = saved_server().ok()?;
        let connector = Arc::new(FakeConnector::default());
        let (window, shell) = open_shell_with(cx, connector, &settings, Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            settings,
        })
    }

    fn list_settings() -> Settings {
        Settings {
            album_layout: AlbumLayout::List,
            start_view: StartView::Albums,
            ..Settings::default()
        }
    }

    #[gpui::test]
    fn the_list_button_shows_albums_as_rows_and_remembers_it(cx: &mut TestAppContext) {
        let opened = open_library(cx, None);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(opened.shows(cx, card_id(0)));

        assert!(click(cx, opened.window, LIST_LAYOUT_ID).is_some());

        assert!(opened.shows(cx, album_row_id(0)));
        assert!(!opened.shows(cx, card_id(0)));
        assert_eq!(
            opened
                .settings
                .saved()
                .map(|settings| settings.album_layout),
            Some(AlbumLayout::List)
        );
    }

    #[gpui::test]
    fn the_library_opens_in_the_saved_layout(cx: &mut TestAppContext) {
        let opened = open_library(cx, Some(list_settings()));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(opened.shows(cx, album_row_id(0)));

        assert!(click(cx, opened.window, GRID_LAYOUT_ID).is_some());

        assert!(opened.shows(cx, card_id(0)));
        assert!(!opened.shows(cx, album_row_id(0)));
    }

    #[gpui::test]
    fn clicking_a_row_opens_the_album_and_hides_the_toggle(cx: &mut TestAppContext) {
        let opened = open_library(cx, Some(list_settings()));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, album_row_id(0)).is_some());

        assert!(opened.opened_album(cx));
        assert!(!opened.shows(cx, LIST_LAYOUT_ID));
    }

    #[gpui::test]
    fn right_clicking_a_row_opens_the_menu_for_that_album(cx: &mut TestAppContext) {
        let opened = open_library(cx, Some(list_settings()));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        let clicked = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.right_click(album_row_id(0), cx);
        });
        assert!(clicked.is_ok(), "the window is open");
        cx.run_until_parked();

        assert_eq!(opened.menu_album(cx), Some(FIRST_ALBUM_TITLE.to_owned()));
    }
}
