use loom_domain::StartView;
use rune::{Color, Cursor, El, Spring, Tx, col, icon, row, text};

use super::screen::Page;
use super::settings::SettingsSection;
use super::{LibraryContent, Screen, Shell};
use crate::keymap::{FOCUS_SEARCH_KEYS, OpenCommandPalette, shortcut_label};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, IconName};

const LIBRARY_SECTION: &str = "Library";
const SETTINGS_LABEL: &str = "Settings";
pub(super) const SETTINGS_ENTRY_ID: &str = "sidebar-settings";
const PLAYLISTS_SCROLL_ID: &str = "sidebar-playlists-scroll";
const LIBRARY_SECTION_KEY: &str = "sidebar-library";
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
const ENTRY_TEXT_WEIGHT: f32 = 400.0;
const SECTION_LABEL_SIZE: f32 = 12.0;
const SECTION_LABEL_WEIGHT: f32 = 400.0;
const SECTION_LABEL_GAP: f32 = 6.0;
const SEARCH_ICON_SIZE: f32 = 14.0;
const SEARCH_HEIGHT: f32 = 32.0;
const SEARCH_PADDING_X: f32 = 10.0;
const SEARCH_GAP: f32 = 8.0;
const SEARCH_TEXT_SIZE: f32 = 13.0;
const SEARCH_TEXT_WEIGHT: f32 = 400.0;
const SEARCH_HINT_SIZE: f32 = 12.0;
const SEARCH_HINT_WEIGHT: f32 = 400.0;
const SEARCH_BORDER: f32 = 1.0;
const SIDEBAR_BORDER: f32 = 1.0;
const SIDEBAR_BORDER_SIDES: [f32; 4] = [0.0, SIDEBAR_BORDER, 0.0, 0.0];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LibraryView {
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
    pub const ALL: [Self; 9] = [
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

    pub const PAGES: [Self; 10] = [
        Self::Home,
        Self::Albums,
        Self::Artists,
        Self::Genres,
        Self::Years,
        Self::Favorites,
        Self::Folders,
        Self::Radio,
        Self::Podcasts,
        Self::Playlists,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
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

    #[must_use]
    pub const fn icon(self) -> IconName {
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

    #[must_use]
    pub const fn entry_id(self) -> &'static str {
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

impl From<StartView> for LibraryView {
    fn from(view: StartView) -> Self {
        match view {
            StartView::Home => Self::Home,
            StartView::Albums => Self::Albums,
            StartView::Artists => Self::Artists,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SidebarEntry {
    id: &'static str,
    icon: IconName,
    label: &'static str,
    selected: bool,
}

impl Shell {
    pub fn show_view(&mut self, view: LibraryView) {
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        let unchanged = *page == Page::Library(view);
        *page = Page::Library(view);
        self.close_details();
        if view != LibraryView::Playlists {
            self.close_playlist();
        }
        if !unchanged || view == LibraryView::Favorites {
            self.refresh_library();
        }
    }
}

fn offers_view(view: LibraryView, content: &LibraryContent) -> bool {
    match (view, content) {
        (LibraryView::Folders, LibraryContent::Ready(browser)) => {
            browser.extras.folders_available()
        }
        (LibraryView::Radio, LibraryContent::Ready(browser)) => browser.extras.radio_available(),
        (LibraryView::Podcasts, LibraryContent::Ready(browser)) => {
            browser.extras.podcasts_available()
        }
        (
            LibraryView::Folders | LibraryView::Radio | LibraryView::Podcasts,
            LibraryContent::Connecting | LibraryContent::Failed(_),
        ) => false,
        _ => true,
    }
}

pub(super) fn render(page: Page, content: &LibraryContent, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let section = col()
        .key(LIBRARY_SECTION_KEY)
        .gap(ENTRY_GAP)
        .child(
            col().px(ENTRY_PADDING_X).pb(SECTION_LABEL_GAP).child(
                text(LIBRARY_SECTION)
                    .font(gpui_text_style(
                        SECTION_LABEL_SIZE,
                        SECTION_LABEL_WEIGHT,
                        scale,
                    ))
                    .color(palette.muted_text.into()),
            ),
        )
        .children(
            LibraryView::ALL
                .into_iter()
                .filter(|view| offers_view(*view, content))
                .map(|view| {
                    sidebar_entry(
                        SidebarEntry {
                            id: view.entry_id(),
                            icon: view.icon(),
                            label: view.label(),
                            selected: page == Page::Library(view),
                        },
                        move |shell: &mut Shell, _: &mut Tx| shell.show_view(view),
                        theme,
                        scale,
                    )
                }),
        );
    let mut sidebar = col()
        .key(SIDEBAR_ID)
        .w(SIDEBAR_WIDTH)
        .h_full()
        .shrink_by(0.0)
        .padding(SIDEBAR_PADDING)
        .gap(SECTION_GAP)
        .fill(palette.sidebar_background.into())
        .border_layout()
        .border_sides(SIDEBAR_BORDER_SIDES, palette.border.into());
    if matches!(content, LibraryContent::Ready(_)) {
        sidebar = sidebar.child(search_button(theme, scale));
    }
    sidebar
        .child(section)
        .child(
            col()
                .key(PLAYLISTS_SCROLL_ID)
                .grow(1.0)
                .min_h(0.0)
                .w_full()
                .scroll(rune::ScrollSpec::default()),
        )
        .child(sidebar_entry(
            SidebarEntry {
                id: SETTINGS_ENTRY_ID,
                icon: IconName::Settings,
                label: SETTINGS_LABEL,
                selected: matches!(page, Page::Settings(_)),
            },
            |shell: &mut Shell, _: &mut Tx| shell.open_settings(SettingsSection::default()),
            theme,
            scale,
        ))
}

fn search_button(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    row()
        .key(SEARCH_BUTTON_ID)
        .h(SEARCH_HEIGHT)
        .px(SEARCH_PADDING_X)
        .items_center()
        .gap(SEARCH_GAP)
        .radius(ENTRY_RADIUS)
        .border_layout()
        .border(SEARCH_BORDER, palette.border.into())
        .fill(palette.surface.into())
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .hover_fill(palette.hover_background.into())
        .on_press(|_: &mut Shell, tx: &mut Tx| tx.dispatch_typed_action::<OpenCommandPalette>())
        .child(icon(IconName::Search.icon(), SEARCH_ICON_SIZE).color(palette.muted_text.into()))
        .child(
            text(SEARCH_LABEL)
                .grow(1.0)
                .font(gpui_text_style(SEARCH_TEXT_SIZE, SEARCH_TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
        .child(
            text(shortcut_label(FOCUS_SEARCH_KEYS))
                .font(gpui_text_style(SEARCH_HINT_SIZE, SEARCH_HINT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn sidebar_entry(
    entry: SidebarEntry,
    on_click: impl Fn(&mut Shell, &mut Tx) + 'static,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let fill = if entry.selected {
        palette.selected_background.into()
    } else {
        Color::TRANSPARENT
    };
    let entry_el = row()
        .key(entry.id)
        .h(ENTRY_HEIGHT)
        .px(ENTRY_PADDING_X)
        .items_center()
        .gap(ENTRY_ICON_GAP)
        .radius(ENTRY_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .fill(fill)
        .on_press(on_click)
        .child(icon(entry.icon.icon(), ENTRY_ICON_SIZE).color(palette.text.into()))
        .child(
            text(entry.label)
                .font(gpui_text_style(ENTRY_TEXT_SIZE, ENTRY_TEXT_WEIGHT, scale))
                .color(palette.text.into()),
        );
    if entry.selected {
        entry_el
    } else {
        entry_el.hover_fill(palette.hover_background.into())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use loom_domain::Settings;
    use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

    use super::{LibraryView, SEARCH_BUTTON_ID, SETTINGS_ENTRY_ID, SIDEBAR_ID, shortcut_label};
    use crate::ServerConnector;
    use crate::fixtures::{FakeConnector, FakeLibrary};
    use crate::keymap::FOCUS_SEARCH_KEYS;
    use crate::shell::test_support::{click, open_library};
    use crate::shell::{Page, Screen, Shell};

    fn press(runtime: &mut Runtime<Shell>, key: Key, mods: Mods) {
        runtime.key(KeyEvent { key, mods });
        runtime.frame(0.0);
    }

    fn shown_page(runtime: &Runtime<Shell>) -> Option<Page> {
        match &runtime.state.screen {
            Screen::Library { page, .. } => Some(*page),
            Screen::Connect(_) => None,
        }
    }

    #[test]
    fn opens_listen_now_by_default() {
        let Some((runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        assert_eq!(shown_page(&runtime), Some(Page::Library(LibraryView::Home)));
    }

    #[test]
    fn opens_on_the_start_view_from_settings() {
        for (start_view, expected) in [
            (loom_domain::StartView::Albums, LibraryView::Albums),
            (loom_domain::StartView::Artists, LibraryView::Artists),
        ] {
            let settings = Settings {
                start_view,
                ..Settings::default()
            };
            let Some((runtime, _executor, _connector)) =
                open_library(FakeLibrary::default(), settings)
            else {
                return;
            };
            assert_eq!(shown_page(&runtime), Some(Page::Library(expected)));
        }
    }

    #[test]
    fn clicking_an_entry_and_pressing_its_shortcut_switch_to_the_same_view() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        runtime.set_key_platform(KeyPlatform::Mac);
        for (view, key, away) in [
            (LibraryView::Artists, '2', '1'),
            (LibraryView::Albums, '1', '2'),
        ] {
            press(
                &mut runtime,
                Key::Command(away),
                Mods {
                    cmd: true,
                    ..Mods::default()
                },
            );
            click(&mut runtime, view.entry_id());
            let clicked = shown_page(&runtime);
            press(
                &mut runtime,
                Key::Command(away),
                Mods {
                    cmd: true,
                    ..Mods::default()
                },
            );
            press(
                &mut runtime,
                Key::Command(key),
                Mods {
                    cmd: true,
                    ..Mods::default()
                },
            );
            assert_eq!(
                clicked,
                Some(Page::Library(view)),
                "clicking {}",
                view.label()
            );
            assert_eq!(shown_page(&runtime), clicked, "{key} opens the same view");
        }
    }

    #[test]
    fn the_settings_shortcut_opens_settings() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        runtime.set_key_platform(KeyPlatform::Mac);
        press(
            &mut runtime,
            Key::Command(','),
            Mods {
                cmd: true,
                ..Mods::default()
            },
        );
        assert_eq!(
            shown_page(&runtime),
            Some(Page::Settings(crate::shell::SettingsSection::General))
        );
    }

    #[test]
    fn the_search_button_shows_its_label_and_shortcut() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        runtime.frame(0.0);
        assert!(runtime.presented(SEARCH_BUTTON_ID).is_some());
        let texts: Vec<String> = runtime
            .elements()
            .into_iter()
            .filter_map(|element| element.text)
            .collect();
        assert!(texts.iter().any(|text| text == "Search music"));
        assert!(texts.contains(&shortcut_label(FOCUS_SEARCH_KEYS)));
        assert!(runtime.try_click(SEARCH_BUTTON_ID).is_ok());
    }

    #[test]
    fn sidebar_and_title_bar_metrics() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        runtime.frame(0.0);
        let rect =
            |runtime: &Runtime<Shell>, key: &str| runtime.presented(key).map(|(rect, _)| rect);
        assert_eq!(rect(&runtime, SIDEBAR_ID), Some([0.0, 52.0, 232.0, 748.0]));
        assert_eq!(rect(&runtime, "title-bar"), Some([0.0, 0.0, 1280.0, 52.0]));
        assert_eq!(
            rect(&runtime, "page-area"),
            Some([232.0, 52.0, 1048.0, 748.0])
        );
        assert_eq!(
            rect(&runtime, "page-layer"),
            Some([232.0, 53.0, 1048.0, 747.0])
        );
        assert_eq!(
            rect(&runtime, SEARCH_BUTTON_ID),
            Some([12.0, 64.0, 207.0, 32.0])
        );
        assert_eq!(
            rect(&runtime, "sidebar-home"),
            Some([12.0, 143.0, 207.0, 30.0])
        );
        assert_eq!(
            rect(&runtime, SETTINGS_ENTRY_ID),
            Some([12.0, 758.0, 207.0, 30.0])
        );
    }

    #[test]
    fn server_specific_entries_stay_hidden_until_reported() {
        let Some((runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), Settings::default())
        else {
            return;
        };
        for view in [
            LibraryView::Folders,
            LibraryView::Radio,
            LibraryView::Podcasts,
        ] {
            assert!(
                runtime.find(view.entry_id()).is_some(),
                "{} is offered",
                view.label()
            );
        }

        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::without_radio()));
        let connection: Arc<dyn ServerConnector> = connector;
        let Some((mut runtime, executor)) =
            crate::shell::test_support::library_runtime(connection, Settings::default())
        else {
            return;
        };
        crate::shell::test_support::pump(&mut runtime, &executor);
        crate::shell::test_support::settle(&mut runtime);
        assert!(runtime.find(LibraryView::Radio.entry_id()).is_none());
        assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());
    }
}
