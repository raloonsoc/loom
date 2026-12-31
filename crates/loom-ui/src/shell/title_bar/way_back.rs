use rune::{Cursor, El, Spring, Tx, icon, row, text};

use super::{
    BREADCRUMB_GAP, BREADCRUMB_PADDING_X, BREADCRUMB_ROOT_ID, BREADCRUMB_SIZE, BUTTON_SIZE,
};
use crate::shell::Shell;
use crate::shell::library::LibraryContent;
use crate::shell::screen::{Page, Screen};
use crate::shell::sidebar::LibraryView;
use crate::theme::gpui_text_style;
use crate::visual::button_press;
use crate::{ActiveTheme, IconName};

const LABEL_PREFIX: &str = "Back to";
const PLACE_WEIGHT: f32 = 600.0;
const CHEVRON_SIZE: f32 = 18.0;

impl Shell {
    pub(super) fn way_back(&self) -> Option<&str> {
        let Screen::Library {
            page: Page::Library(view),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        else {
            return None;
        };
        let artist = match (&browser.album, &browser.artist) {
            (None, None) => return browser.filtered.as_ref().map(|_| view.label()),
            (None, Some(_)) => None,
            (Some(_), artist) => artist.as_ref().and_then(|artist| artist.title.as_deref()),
        };
        let filtered = browser
            .filtered
            .as_ref()
            .map(|filtered| filtered.title.as_str());
        Some(artist.or(filtered).unwrap_or(view.label()))
    }

    pub(super) fn shows_a_playlist(&self) -> bool {
        matches!(
            &self.screen,
            Screen::Library {
                page: Page::Library(LibraryView::Playlists),
                content: LibraryContent::Ready(browser),
                ..
            } if browser.playlist.is_some()
        )
    }

    pub(super) fn page_shows_its_name(&self) -> bool {
        matches!(
            &self.screen,
            Screen::Library {
                page: Page::Library(
                    LibraryView::Home
                        | LibraryView::Albums
                        | LibraryView::Artists
                        | LibraryView::Genres
                        | LibraryView::Years
                        | LibraryView::Favorites
                ),
                content: LibraryContent::Ready(_),
                ..
            }
        )
    }
}

pub(super) fn render(place: &str, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let colors = theme.quiet_button_colors();
    let button = row()
        .fill(colors.base.into())
        .group_fill(colors.hover.into())
        .size(BUTTON_SIZE, BUTTON_SIZE)
        .shrink_by(0.0)
        .center()
        .radius(BUTTON_SIZE / 2.0)
        .border_layout()
        .border(theme.quiet_edge_width(), theme.quiet_edge().into())
        .motion(Spring::NONE)
        .child(icon(IconName::ChevronLeft.icon(), CHEVRON_SIZE).color(palette.text.into()));
    let label = format!("{LABEL_PREFIX} {place}");
    button_press(
        row()
            .key(BREADCRUMB_ROOT_ID)
            .min_w(0.0)
            .ml(BREADCRUMB_GAP)
            .mr(BREADCRUMB_PADDING_X)
            .items_center()
            .gap(BREADCRUMB_GAP)
            .keeps_text_selection()
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .role("button")
            .label(&label)
            .help(&label)
            .on_press(|shell: &mut Shell, _: &mut Tx| shell.close_detail()),
    )
    .child(button)
    .child(
        text(place.to_owned())
            .min_w(0.0)
            .truncate()
            .font(gpui_text_style(BREADCRUMB_SIZE, PLACE_WEIGHT, scale))
            .color(palette.text.into()),
    )
}
