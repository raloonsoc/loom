use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px, svg,
};

use gpui_kit::TestSupportExt;
use gpui_kit::prelude::FluentBuilder;

use super::library::LibraryContent;
use super::playlist_shelf::PlaylistShelf;
use super::settings::SettingsSection;
use super::{AppShell, Page, Screen};
use crate::assets::IconName;
use crate::keymap::{FOCUS_SEARCH_KEYS, shortcut_label};
use crate::theme::{over_backdrop, palette};

const LIBRARY_SECTION: &str = "Library";
const SETTINGS_LABEL: &str = "Settings";
pub(super) const SETTINGS_ENTRY_ID: &str = "sidebar-settings";
const PLAYLISTS_SCROLL_ID: &str = "sidebar-playlists-scroll";
pub(super) const SEARCH_BUTTON_ID: &str = "sidebar-search";
const SEARCH_LABEL: &str = "Search music";

pub(super) const SIDEBAR_ID: &str = "sidebar";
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
const SEARCH_ICON_SIZE: f32 = 14.0;
const SEARCH_HEIGHT: f32 = 32.0;
const SEARCH_PADDING_X: f32 = 10.0;
const SEARCH_GAP: f32 = 8.0;
const SEARCH_TEXT_SIZE: f32 = 13.0;
const SEARCH_HINT_SIZE: f32 = 12.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum LibraryView {
    Home,
    #[default]
    Albums,
    Artists,
    Genres,
    Years,
    Favorites,
    Folders,
    Radio,
    Podcasts,
    Playlists,
}

impl LibraryView {
    const ALL: [Self; 9] = [
        Self::Home,
        Self::Albums,
        Self::Artists,
        Self::Genres,
        Self::Years,
        Self::Favorites,
        Self::Folders,
        Self::Radio,
        Self::Podcasts,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::Home => "Listen now",
            Self::Albums => "Albums",
            Self::Artists => "Artists",
            Self::Genres => "Genres",
            Self::Years => "Years",
            Self::Favorites => "Favorites",
            Self::Folders => "Folders",
            Self::Radio => "Radio",
            Self::Podcasts => "Podcasts",
            Self::Playlists => "Playlists",
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Home => IconName::Home,
            Self::Albums => IconName::Album,
            Self::Artists => IconName::Artist,
            Self::Genres => IconName::MusicNote,
            Self::Years => IconName::Clock,
            Self::Favorites => IconName::Heart,
            Self::Folders => IconName::Folder,
            Self::Radio => IconName::Radio,
            Self::Podcasts => IconName::Podcast,
            Self::Playlists => IconName::Playlist,
        }
    }

    pub(super) const fn entry_id(self) -> &'static str {
        match self {
            Self::Home => "sidebar-home",
            Self::Albums => "sidebar-albums",
            Self::Artists => "sidebar-artists",
            Self::Genres => "sidebar-genres",
            Self::Years => "sidebar-years",
            Self::Favorites => "sidebar-favorites",
            Self::Folders => "sidebar-folders",
            Self::Radio => "sidebar-radio",
            Self::Podcasts => "sidebar-podcasts",
            Self::Playlists => "sidebar-playlists",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SidebarEntry {
    pub(super) id: &'static str,
    pub(super) icon: IconName,
    pub(super) label: &'static str,
    pub(super) selected: bool,
}

impl AppShell {
    pub(super) fn show_view(&mut self, view: LibraryView, cx: &mut Context<Self>) {
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        let unchanged = *page == Page::Library(view);
        *page = Page::Library(view);
        self.collapse_now_playing(cx);
        self.close_action_menu(cx);
        self.close_details(cx);
        if view != LibraryView::Playlists {
            self.close_playlist(cx);
        }
        if !unchanged || view == LibraryView::Favorites {
            self.refresh_library(cx);
        }
        cx.notify();
    }

    fn offers_view(view: LibraryView, content: &LibraryContent, cx: &Context<Self>) -> bool {
        match (view, content) {
            (LibraryView::Folders, LibraryContent::Ready(browser)) => {
                browser.extras.folder_view.read(cx).available()
            }
            (LibraryView::Radio, LibraryContent::Ready(browser)) => {
                browser.extras.radio.read(cx).available()
            }
            (LibraryView::Podcasts, LibraryContent::Ready(browser)) => {
                browser.extras.podcasts.read(cx).available()
            }
            (
                LibraryView::Folders | LibraryView::Radio | LibraryView::Podcasts,
                LibraryContent::Connecting | LibraryContent::Failed(_),
            ) => false,
            _ => true,
        }
    }

    fn playlist_shelf(content: &LibraryContent) -> Option<Entity<PlaylistShelf>> {
        match content {
            LibraryContent::Ready(browser) => Some(browser.shelf.clone()),
            LibraryContent::Connecting | LibraryContent::Failed(_) => None,
        }
    }

    fn render_search_button(
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement> {
        let LibraryContent::Ready(_) = content else {
            return None;
        };
        Some(
            div()
                .id(SEARCH_BUTTON_ID)
                .test_support()
                .h(px(SEARCH_HEIGHT))
                .px(px(SEARCH_PADDING_X))
                .flex()
                .items_center()
                .gap(px(SEARCH_GAP))
                .rounded(px(ENTRY_RADIUS))
                .border_1()
                .border_color(palette(cx).border)
                .bg(palette(cx).surface)
                .cursor_pointer()
                .hover(|button| button.bg(palette(cx).hover_background))
                .on_click(cx.listener(|shell, _, window, cx| {
                    shell.open_command_palette(window, cx);
                }))
                .child(
                    svg()
                        .path(IconName::Search.path())
                        .size(px(SEARCH_ICON_SIZE))
                        .text_color(palette(cx).muted_text),
                )
                .child(
                    div()
                        .flex_1()
                        .text_size(px(SEARCH_TEXT_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(SEARCH_LABEL),
                )
                .child(
                    div()
                        .text_size(px(SEARCH_HINT_SIZE))
                        .text_color(palette(cx).muted_text)
                        .child(shortcut_label(FOCUS_SEARCH_KEYS, cx)),
                ),
        )
    }

    pub(super) fn render_sidebar(
        page: Page,
        content: &LibraryContent,
        immersive: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let background = if immersive {
            over_backdrop(palette(cx).sidebar_background)
        } else {
            palette(cx).sidebar_background
        };
        div()
            .id(SIDEBAR_ID)
            .test_support()
            .w(px(SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .p(px(SIDEBAR_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(background)
            .border_r_1()
            .border_color(palette(cx).border)
            .children(Self::render_search_button(content, cx))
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
                            .text_color(palette(cx).muted_text)
                            .child(LIBRARY_SECTION),
                    )
                    .children(
                        LibraryView::ALL
                            .into_iter()
                            .filter(|view| Self::offers_view(*view, content, cx))
                            .map(|view| {
                                Self::render_sidebar_entry(
                                    SidebarEntry {
                                        id: view.entry_id(),
                                        icon: view.icon(),
                                        label: view.label(),
                                        selected: page == Page::Library(view),
                                    },
                                    move |shell, cx| shell.show_view(view, cx),
                                    cx,
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .id(PLAYLISTS_SCROLL_ID)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(Self::playlist_shelf(content)),
            )
            .child(Self::render_sidebar_entry(
                SidebarEntry {
                    id: SETTINGS_ENTRY_ID,
                    icon: IconName::Settings,
                    label: SETTINGS_LABEL,
                    selected: matches!(page, Page::Settings(_)),
                },
                |shell, cx| shell.open_settings(SettingsSection::default(), cx),
                cx,
            ))
    }

    pub(super) fn render_sidebar_entry(
        entry: SidebarEntry,
        on_click: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let SidebarEntry {
            id,
            icon,
            label,
            selected,
        } = entry;
        div()
            .id(id)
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
                |entry| entry.bg(palette(cx).selected_background),
                |entry| entry.hover(|entry| entry.bg(palette(cx).hover_background)),
            )
            .on_click(cx.listener(move |shell, _, _, cx| on_click(shell, cx)))
            .child(
                svg()
                    .path(icon.path())
                    .size(px(ENTRY_ICON_SIZE))
                    .text_color(palette(cx).text),
            )
            .child(label)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};

    use super::*;
    use crate::app_shell::test_support::{
        MemorySettings, open_shell, open_shell_with, saved_server,
    };
    use crate::keymap::{SHOW_ALBUMS_KEYS, SHOW_ARTISTS_KEYS};
    use crate::settings_store::SettingsStore;
    use loom_domain::Settings;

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
            Screen::Library {
                page: Page::Library(view),
                ..
            } => Some(view),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    #[gpui::test]
    fn opens_listen_now_by_default(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = saved_server().ok().and_then(|server| {
            settings.save(&Settings::default()).ok()?;
            open_shell_with(cx, Arc::default(), &settings, Some(server)).ok()
        });
        assert!(opened.is_some(), "the library opens");
        let Some((_window, shell)) = opened else {
            return;
        };

        let view = cx.read(|cx| match shell.read(cx).screen {
            Screen::Library {
                page: Page::Library(view),
                ..
            } => Some(view),
            Screen::Library { .. } | Screen::Connect(_) => None,
        });

        assert_eq!(view, Some(LibraryView::Home));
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
