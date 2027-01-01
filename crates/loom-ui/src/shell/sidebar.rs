use loom_domain::{SidebarMode, StartView};
use rune::{Color, Cursor, Cx, El, Spring, Tx, col, el, icon, row, text};

use super::chrome::{EDGE_GAP, PANE_BORDER, PANE_RADIUS, sidebar_pane};
use super::immersive::Immersion;
use super::playlist_shelf;
use super::screen::Page;
use super::settings::SettingsSection;
use super::title_bar::{self, window_frame::WindowFrame};
use super::{LibraryContent, Screen, Shell};
use crate::keymap::{FOCUS_SEARCH_KEYS, OpenCommandPalette, shortcut_keycaps, shortcut_label};
use crate::theme::FOCUS_RING_WIDTH;
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::visual::hoverable;
use crate::visual::outline_selected;
use crate::{ActiveTheme, IconName, ServerLink};

pub(super) mod rail;

const LIBRARY_SECTION: &str = "Library";
const SETTINGS_LABEL: &str = "Settings";
pub(super) const CONNECTION_ENTRY_ID: &str = "sidebar-connection";
const CONNECTION_LABEL: &str = "Not connected";
pub(super) const SETTINGS_ENTRY_ID: &str = "sidebar-settings";
const PLAYLISTS_SCROLL_ID: &str = "sidebar-playlists-scroll";
const LIBRARY_SECTION_KEY: &str = "sidebar-library";
pub(super) const SEARCH_BUTTON_ID: &str = "sidebar-search";
const SEARCH_LABEL: &str = "Search music";

pub(super) const SIDEBAR_ID: &str = "sidebar";
pub(super) const SIDEBAR_PADDING: f32 = 12.0;
const SECTION_GAP: f32 = 20.0;
const ENTRY_GAP: f32 = 2.0;
const ENTRY_HEIGHT: f32 = 30.0;
const ENTRY_PADDING_X: f32 = 8.0;
const ENTRY_RADIUS: f32 = 10.0;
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
    pub(super) mode: SidebarMode,
}

impl Shell {
    pub fn show_view(&mut self, view: LibraryView, tx: &mut Tx) {
        self.close_sort_menu();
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
    cx: &Cx<Shell>,
    window: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
    frame: WindowFrame,
) -> El {
    let Screen::Library { page, content, .. } = &shell.screen else {
        return el();
    };
    let page = *page;
    let theme = &immersion.theme(&window.on_glass());
    let palette = &theme.palette;
    let mode = shell.sidebar_mode();
    let section = col()
        .key(LIBRARY_SECTION_KEY)
        .gap(ENTRY_GAP)
        .child(
            col()
                .animated_height_auto(!mode.is_compact(), rail::slide())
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
                            mode,
                        },
                        move |shell: &mut Shell, tx: &mut Tx| shell.show_view(view, tx),
                        theme,
                        scale,
                    )
                }),
        );
    let mut entries = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .px(SIDEBAR_PADDING - PANE_BORDER)
        .pt(SECTION_GAP)
        .pb(SIDEBAR_PADDING - PANE_BORDER)
        .gap(SECTION_GAP);
    if matches!(content, LibraryContent::Ready(_)) {
        entries = entries.child(search_button(mode, theme, scale));
    }
    let mut playlists = fade_edges(
        palette,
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
    let connection = connection_entry(content, mode, theme, scale);
    let entries = entries.child(section).child(playlists).children(connection);
    let entries = entries.child(sidebar_entry(
        SidebarEntry {
            id: SETTINGS_ENTRY_ID,
            icon: IconName::Settings,
            label: SETTINGS_LABEL,
            selected: matches!(page, Page::Settings(_)),
            mode,
        },
        |shell: &mut Shell, tx: &mut Tx| shell.open_settings(SettingsSection::default(), tx),
        theme,
        scale,
    ));
    let panel = col()
        .key(SIDEBAR_ID)
        .pin(Some(EDGE_GAP), Some(EDGE_GAP), None, Some(EDGE_GAP))
        .animated_width(rail::width(mode), rail::slide())
        .hit()
        .child(title_bar::render_brand(cx, mode, theme, scale, frame))
        .child(entries);
    sidebar_pane(panel, window, immersion).clip_rounded(PANE_RADIUS)
}

fn connection_entry(
    content: &LibraryContent,
    mode: SidebarMode,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let LibraryContent::Ready(browser) = content else {
        return None;
    };
    (browser.link == ServerLink::Unreachable).then(|| {
        sidebar_entry(
            SidebarEntry {
                id: CONNECTION_ENTRY_ID,
                icon: IconName::Refresh,
                label: CONNECTION_LABEL,
                selected: false,
                mode,
            },
            |shell: &mut Shell, _: &mut Tx| shell.reach_server_now(),
            theme,
            scale,
        )
    })
}

fn search_button(mode: SidebarMode, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let button = hoverable(row(), palette)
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
        .on_press(|_: &mut Shell, tx: &mut Tx| tx.dispatch_typed_action::<OpenCommandPalette>())
        .child(rail::icon_slot(
            SEARCH_BUTTON_ID,
            mode,
            SEARCH_ICON_SIZE,
            SEARCH_PADDING_X + SEARCH_BORDER,
            icon(IconName::Search.icon(), SEARCH_ICON_SIZE).color(palette.muted_text.into()),
        ));
    let button = rail::named(button, mode, SEARCH_LABEL);
    if mode.is_compact() {
        return button.help_keys(shortcut_keycaps(FOCUS_SEARCH_KEYS));
    }
    button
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
        .child(rail::icon_slot(
            entry.id,
            entry.mode,
            ENTRY_ICON_SIZE,
            ENTRY_PADDING_X,
            icon(entry.icon.icon(), ENTRY_ICON_SIZE).color(palette.text.into()),
        ))
        .children((!entry.mode.is_compact()).then(|| {
            text(entry.label)
                .font(gpui_text_style(ENTRY_TEXT_SIZE, ENTRY_TEXT_WEIGHT, scale))
                .color(palette.text.into())
        }));
    let entry_el = rail::named(entry_el, entry.mode, entry.label);
    if entry.selected {
        outline_selected(entry_el, palette)
    } else {
        hoverable(entry_el, palette)
    }
}

#[cfg(test)]
mod tests;
