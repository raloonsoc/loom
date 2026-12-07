use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    Anchor, AnyElement, ClickEvent, Context, ElementId, InteractiveElement, IntoElement,
    ParentElement, Pixels, Point, ScrollStrategy, StatefulInteractiveElement, Styled,
    TestSupportExt, Window, anchored, deferred, div, px, svg,
};
use loom_domain::AlbumSort;
use loom_subsonic::AlbumListType;

use super::{AlbumGrid, AlbumLoad};
use crate::app_shell::glass::glass_surface;
use crate::assets::IconName;
use crate::keymap::{ACTION_MENU_CONTEXT, MenuBack, MenuConfirm, MenuDown, MenuUp};
use crate::theme::palette;

pub(in crate::app_shell) const SORT_BUTTON_ID: &str = "album-sort";
pub(in crate::app_shell) const SORT_MENU_ID: &str = "album-sort-menu";
const SORT_OPTION_PREFIX: &str = "album-sort-option";

const TITLE_LABEL: &str = "Title";
const ARTIST_LABEL: &str = "Artist";
const RECENTLY_ADDED_LABEL: &str = "Recently added";
const MOST_PLAYED_LABEL: &str = "Most played";
const RECENTLY_PLAYED_LABEL: &str = "Recently played";

const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_GAP: f32 = 6.0;
const BUTTON_RADIUS: f32 = 8.0;
const BUTTON_TEXT_SIZE: f32 = 13.0;
const BUTTON_ICON_SIZE: f32 = 14.0;
const MENU_PRIORITY: usize = 1;
const WINDOW_MARGIN: f32 = 8.0;
const MENU_OFFSET_Y: f32 = 6.0;
const MENU_WIDTH: f32 = 200.0;
const MENU_RADIUS: f32 = 12.0;
const MENU_PADDING: f32 = 6.0;
const ROW_HEIGHT: f32 = 32.0;
const ROW_RADIUS: f32 = 8.0;
const ROW_PADDING_X: f32 = 8.0;
const ROW_TEXT_SIZE: f32 = 13.0;
const CHECK_SIZE: f32 = 14.0;

pub(in crate::app_shell) const fn sort_label(sort: AlbumSort) -> &'static str {
    match sort {
        AlbumSort::Title => TITLE_LABEL,
        AlbumSort::Artist => ARTIST_LABEL,
        AlbumSort::RecentlyAdded => RECENTLY_ADDED_LABEL,
        AlbumSort::MostPlayed => MOST_PLAYED_LABEL,
        AlbumSort::RecentlyPlayed => RECENTLY_PLAYED_LABEL,
    }
}

pub(in crate::app_shell) fn sort_option_id(position: usize) -> ElementId {
    (SORT_OPTION_PREFIX, position).into()
}

pub(super) struct SortMenu {
    position: Point<Pixels>,
    highlighted: Option<usize>,
}

pub(in crate::app_shell) struct AlbumSortChanged(pub(in crate::app_shell) AlbumSort);

impl AlbumGrid {
    pub(in crate::app_shell) fn set_sort(&mut self, sort: AlbumSort, cx: &mut Context<Self>) {
        self.sort_menu = None;
        if self.sort == sort {
            cx.notify();
            return;
        }
        self.sort = sort;
        self.cards.clear();
        self.load = AlbumLoad::Loading;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.loading = Self::load_albums(Arc::clone(&self.library), AlbumListType::from(sort), cx);
        cx.emit(AlbumSortChanged(sort));
        cx.notify();
    }

    fn open_sort_menu(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.sort_menu = Some(SortMenu {
            position,
            highlighted: AlbumSort::ALL.iter().position(|sort| *sort == self.sort),
        });
        cx.defer_in(window, |grid, window, cx| {
            window.focus(&grid.sort_focus, cx);
        });
        cx.notify();
    }

    fn close_sort_menu(&mut self, cx: &mut Context<Self>) {
        if self.sort_menu.take().is_some() {
            cx.notify();
        }
    }

    fn move_sort_highlight(&mut self, step: isize, cx: &mut Context<Self>) {
        let Some(menu) = self.sort_menu.as_mut() else {
            return;
        };
        let last = AlbumSort::ALL.len() - 1;
        menu.highlighted = Some(match menu.highlighted {
            Some(current) => current.saturating_add_signed(step).min(last),
            None if step < 0 => last,
            None => 0,
        });
        cx.notify();
    }

    fn confirm_sort(&mut self, cx: &mut Context<Self>) {
        let chosen = self
            .sort_menu
            .as_ref()
            .and_then(|menu| menu.highlighted)
            .and_then(|position| AlbumSort::ALL.get(position).copied());
        if let Some(sort) = chosen {
            self.set_sort(sort, cx);
        }
    }

    pub(super) fn render_sort_button(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        div()
            .id(SORT_BUTTON_ID)
            .test_support()
            .h(px(BUTTON_HEIGHT))
            .px(px(BUTTON_PADDING_X))
            .flex()
            .flex_none()
            .items_center()
            .gap(px(BUTTON_GAP))
            .rounded(px(BUTTON_RADIUS))
            .cursor_pointer()
            .text_size(px(BUTTON_TEXT_SIZE))
            .hover(|style| style.bg(palette(cx).hover_background))
            .on_click(cx.listener(|grid, event: &ClickEvent, window, cx| {
                if grid.sort_menu.is_some() {
                    grid.close_sort_menu(cx);
                    return;
                }
                grid.open_sort_menu(event.position(), window, cx);
            }))
            .child(
                svg()
                    .path(IconName::Sort.path())
                    .size(px(BUTTON_ICON_SIZE))
                    .text_color(palette(cx).muted_text),
            )
            .child(sort_label(self.sort))
            .child(
                svg()
                    .path(IconName::Collapse.path())
                    .size(px(BUTTON_ICON_SIZE))
                    .text_color(palette(cx).muted_text),
            )
    }

    pub(super) fn render_sort_menu(&self, cx: &Context<Self>) -> Option<AnyElement> {
        let menu = self.sort_menu.as_ref()?;
        let rows = AlbumSort::ALL
            .iter()
            .enumerate()
            .map(|(position, sort)| {
                self.render_sort_option(position, *sort, menu.highlighted == Some(position), cx)
            })
            .collect::<Vec<_>>();
        let panel = glass_surface(
            div()
                .id(SORT_MENU_ID)
                .test_support()
                .key_context(ACTION_MENU_CONTEXT)
                .track_focus(&self.sort_focus)
                .occlude()
                .w(px(MENU_WIDTH))
                .p(px(MENU_PADDING))
                .mt(px(MENU_OFFSET_Y))
                .flex()
                .flex_col()
                .text_color(palette(cx).text)
                .on_mouse_down_out(cx.listener(|grid, _, _, cx| grid.close_sort_menu(cx)))
                .on_action(cx.listener(|grid, _: &MenuUp, _, cx| grid.move_sort_highlight(-1, cx)))
                .on_action(cx.listener(|grid, _: &MenuDown, _, cx| grid.move_sort_highlight(1, cx)))
                .on_action(cx.listener(|grid, _: &MenuConfirm, _, cx| grid.confirm_sort(cx)))
                .on_action(cx.listener(|grid, _: &MenuBack, _, cx| grid.close_sort_menu(cx)))
                .children(rows),
            MENU_RADIUS,
            cx,
        );
        Some(
            deferred(
                anchored()
                    .position(menu.position)
                    .anchor(Anchor::TopRight)
                    .snap_to_window_with_margin(px(WINDOW_MARGIN))
                    .child(panel),
            )
            .with_priority(MENU_PRIORITY)
            .into_any_element(),
        )
    }

    fn render_sort_option(
        &self,
        position: usize,
        sort: AlbumSort,
        highlighted: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let current = self.sort == sort;
        div()
            .id(sort_option_id(position))
            .test_support()
            .h(px(ROW_HEIGHT))
            .px(px(ROW_PADDING_X))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(ROW_RADIUS))
            .cursor_pointer()
            .text_size(px(ROW_TEXT_SIZE))
            .when(highlighted, |row| row.bg(palette(cx).hover_background))
            .on_hover(cx.listener(move |grid, hovered: &bool, _, cx| {
                if let Some(menu) = grid.sort_menu.as_mut().filter(|_| *hovered) {
                    menu.highlighted = Some(position);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |grid, _, _, cx| grid.set_sort(sort, cx)))
            .child(sort_label(sort))
            .when(current, |row| {
                row.child(
                    svg()
                        .path(IconName::Check.path())
                        .size(px(CHECK_SIZE))
                        .text_color(palette(cx).accent),
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_domain::{AlbumSort, Settings, StartView};
    use loom_subsonic::AlbumListType;

    use super::{SORT_BUTTON_ID, SORT_MENU_ID, sort_option_id};
    use crate::app_shell::album_grid::AlbumGrid;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{
        FakeConnector, MemorySettings, click, open_shell_with, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};
    use crate::settings_store::SettingsStore;

    const ARTIST_OPTION: usize = 1;

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
        settings: Arc<MemorySettings>,
    }

    impl Opened {
        fn grid(&self, cx: &TestAppContext) -> Option<Entity<AlbumGrid>> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => Some(browser.grid.clone()),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn shown_sort(&self, cx: &TestAppContext) -> Option<AlbumSort> {
            let grid = self.grid(cx)?;
            Some(cx.read(|cx| grid.read(cx).sort))
        }

        fn last_request(&self) -> Option<AlbumListType> {
            self.connector.library.album_requests().last().cloned()
        }

        fn saved_sort(&self) -> Option<AlbumSort> {
            self.settings.saved().map(|settings| settings.album_sort)
        }

        fn press(&self, cx: &mut TestAppContext, key: &str) {
            let pressed = cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.press(key, cx);
            });
            assert!(pressed.is_ok(), "the window is open");
            cx.run_until_parked();
        }

        fn shows(&self, cx: &mut TestAppContext, id: &'static str) -> bool {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(id).is_some()
            })
            .unwrap_or(false)
        }
    }

    fn open_library(cx: &mut TestAppContext, saved: Option<Settings>) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::default());
        let settings = Arc::new(MemorySettings::default());
        if let Some(saved) = saved {
            settings.save(&saved).ok()?;
        }
        let server = saved_server().ok()?;
        let (window, shell) =
            open_shell_with(cx, Arc::clone(&connector), &settings, Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
            settings,
        })
    }

    #[gpui::test]
    fn choosing_a_sort_reloads_the_albums_in_that_order_and_saves_it(cx: &mut TestAppContext) {
        let opened = open_library(cx, None);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert_eq!(
            opened.last_request(),
            Some(AlbumListType::from(AlbumSort::Title))
        );

        assert!(click(cx, opened.window, SORT_BUTTON_ID).is_some());
        assert!(click(cx, opened.window, sort_option_id(ARTIST_OPTION)).is_some());

        assert_eq!(
            opened.last_request(),
            Some(AlbumListType::from(AlbumSort::Artist))
        );
        assert_eq!(opened.shown_sort(cx), Some(AlbumSort::Artist));
        assert_eq!(opened.saved_sort(), Some(AlbumSort::Artist));
        assert!(!opened.shows(cx, SORT_MENU_ID));
    }

    #[gpui::test]
    fn the_library_opens_in_the_saved_order(cx: &mut TestAppContext) {
        let saved = Settings {
            album_sort: AlbumSort::RecentlyAdded,
            start_view: StartView::Albums,
            ..Settings::default()
        };
        let opened = open_library(cx, Some(saved));
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert_eq!(
            opened.connector.library.album_requests().first().cloned(),
            Some(AlbumListType::from(AlbumSort::RecentlyAdded))
        );
        assert_eq!(opened.shown_sort(cx), Some(AlbumSort::RecentlyAdded));
    }

    #[gpui::test]
    fn arrow_keys_pick_the_next_order(cx: &mut TestAppContext) {
        let opened = open_library(cx, None);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(click(cx, opened.window, SORT_BUTTON_ID).is_some());
        opened.press(cx, "down");
        opened.press(cx, "enter");

        assert_eq!(
            opened.last_request(),
            Some(AlbumListType::from(AlbumSort::Artist))
        );
    }

    #[gpui::test]
    fn escape_closes_the_sort_menu_without_reloading(cx: &mut TestAppContext) {
        let opened = open_library(cx, None);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        let requests = opened.connector.library.album_requests().len();

        assert!(click(cx, opened.window, SORT_BUTTON_ID).is_some());
        assert!(opened.shows(cx, SORT_MENU_ID));
        opened.press(cx, "escape");

        assert!(!opened.shows(cx, SORT_MENU_ID));
        assert_eq!(opened.connector.library.album_requests().len(), requests);
    }

    #[gpui::test]
    fn refreshing_keeps_the_chosen_order(cx: &mut TestAppContext) {
        let opened = open_library(cx, None);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        let grid = opened.grid(cx);
        assert!(grid.is_some(), "the grid is shown");
        let Some(grid) = grid else { return };

        grid.update(cx, |grid, cx| grid.set_sort(AlbumSort::MostPlayed, cx));
        cx.run_until_parked();
        grid.update(cx, AlbumGrid::refresh);
        cx.run_until_parked();

        assert_eq!(
            opened.last_request(),
            Some(AlbumListType::from(AlbumSort::MostPlayed))
        );
    }
}
