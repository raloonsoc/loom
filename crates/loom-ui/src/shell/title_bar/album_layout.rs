use loom_domain::AlbumLayout;
use rune::{Color, Cursor, El, Spring, Transition, Tx, icon, row};

use super::{LibraryView, Page, Screen, Shell};
use crate::shell::library::{ShownPage, ViewPage};
use crate::visual::{button_press, outline_selected};
use crate::{ActiveTheme, IconName};

const TOGGLE_ID: &str = "album-layout";
const GRID_LAYOUT_ID: &str = "album-layout-grid";
const LIST_LAYOUT_ID: &str = "album-layout-list";
const TOGGLE_GAP: f32 = 4.0;
const TOGGLE_MARGIN_RIGHT: f32 = 8.0;
const BUTTON_SIZE: f32 = 32.0;
const BUTTON_RADIUS: f32 = 8.0;
const BORDER: f32 = 1.0;
const ICON_SIZE: f32 = 16.0;

impl Shell {
    pub(in crate::shell) fn shown_albums(&self) -> Option<&ViewPage> {
        let Screen::Library {
            page: Page::Library(LibraryView::Albums),
            ..
        } = &self.screen
        else {
            return None;
        };
        let browser = self.browser()?;
        if let Some(ShownPage::View(LibraryView::Albums, _)) = browser.shown(LibraryView::Albums) {
            browser.view_page(LibraryView::Albums)
        } else {
            None
        }
    }

    fn set_album_layout(&mut self, layout: AlbumLayout, tx: &mut Tx) {
        let Some(page) = self.shown_albums() else {
            return;
        };
        if layout != self.settings.album_layout {
            page.scroll.reset(tx);
            self.change_settings(|settings| settings.album_layout = layout);
        }
    }
}

pub(super) fn render(shell: &Shell, theme: &ActiveTheme) -> Option<El> {
    shell.shown_albums()?;
    let palette = &theme.palette;
    let button = |key, glyph: IconName, layout, label| {
        let active = layout == shell.settings.album_layout;
        let (fill, tint) = if active {
            (palette.hover_background.into(), palette.text)
        } else {
            (Color::TRANSPARENT, palette.muted_text)
        };
        let button = row()
            .key(key)
            .size(BUTTON_SIZE, BUTTON_SIZE)
            .center()
            .radius(BUTTON_RADIUS)
            .border_layout()
            .border(BORDER, palette.border.into())
            .fill(fill)
            .hover_fill(palette.hover_background.into())
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .label(label)
            .help(label)
            .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.set_album_layout(layout, tx))
            .focusable(false)
            .child(icon(glyph.icon(), ICON_SIZE).color(tint.into()));
        let button = if active {
            outline_selected(button, palette)
        } else {
            button
        };
        button_press(button)
    };
    Some(
        row()
            .key(TOGGLE_ID)
            .transition(Transition::none())
            .mount_whole()
            .gap(TOGGLE_GAP)
            .mr(TOGGLE_MARGIN_RIGHT)
            .shrink_by(0.0)
            .child(button(
                GRID_LAYOUT_ID,
                IconName::GridView,
                AlbumLayout::Grid,
                "Grid view",
            ))
            .child(button(
                LIST_LAYOUT_ID,
                IconName::ListView,
                AlbumLayout::List,
                "List view",
            )),
    )
}
