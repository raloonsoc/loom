use loom_domain::StartView;
use rune::{Color, Cursor, El, Spring, Tx, col, icon, row, text};

use super::immersive::Immersion;
use super::playlist_shelf;
use super::screen::Page;
use super::settings::SettingsSection;
use super::{LibraryContent, Screen, Shell};
use crate::keymap::{FOCUS_SEARCH_KEYS, OpenCommandPalette, shortcut_label};
use crate::theme::FOCUS_RING_WIDTH;
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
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
const FOCUS_RING_ROOM: f32 = FOCUS_RING_WIDTH + playlist_shelf::INPUT_FOCUS_OFFSET;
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
pub(super) struct SidebarEntry {
    pub(super) id: &'static str,
    pub(super) icon: IconName,
    pub(super) label: &'static str,
    pub(super) selected: bool,
}

impl Shell {
    pub fn show_view(&mut self, view: LibraryView, tx: &mut Tx) {
        self.close_album_sort_menu();
        self.close_action_menu();
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        let unchanged = *page == Page::Library(view);
        *page = Page::Library(view);
        self.collapse_now_playing(tx);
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

pub(super) fn render(
    shell: &Shell,
    page: Page,
    content: &LibraryContent,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> El {
    let theme = &immersion.theme(theme);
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
                        move |shell: &mut Shell, tx: &mut Tx| shell.show_view(view, tx),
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
        .fill(immersion.chrome(palette.sidebar_background).into())
        .border_layout()
        .border_sides(SIDEBAR_BORDER_SIDES, palette.border.into());
    if matches!(content, LibraryContent::Ready(_)) {
        sidebar = sidebar.child(search_button(theme, scale));
    }
    let mut playlists = fade_edges(
        col()
            .key(PLAYLISTS_SCROLL_ID)
            .grow(1.0)
            .min_h(0.0)
            .mx(-FOCUS_RING_ROOM)
            .mt(-FOCUS_RING_ROOM)
            .px(FOCUS_RING_ROOM)
            .pt(FOCUS_RING_ROOM)
            .scroll(rune::ScrollSpec::default()),
    );
    if matches!(content, LibraryContent::Ready(_)) {
        playlists = playlists.child(super::playlist_shelf::render(
            shell, theme, scale, immersion,
        ));
    }
    sidebar.child(section).child(playlists).child(sidebar_entry(
        SidebarEntry {
            id: SETTINGS_ENTRY_ID,
            icon: IconName::Settings,
            label: SETTINGS_LABEL,
            selected: matches!(page, Page::Settings(_)),
        },
        |shell: &mut Shell, tx: &mut Tx| shell.open_settings(SettingsSection::default(), tx),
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

pub(super) fn sidebar_entry(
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
mod tests;
