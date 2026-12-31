use loom_domain::AlbumLayout;
use rune::{Color, Cursor, El, Spring, Transition, Tx, icon, row};

use super::{LibraryView, Page, Screen, Shell};
use crate::shell::library::{ShownPage, ViewPage};
use crate::visual::hoverable;
use crate::visual::{button_press, outline_selected};
use crate::{ActiveTheme, IconName};

const TOGGLE_ID: &str = "album-layout";
const GRID_LAYOUT_ID: &str = "album-layout-grid";
const LIST_LAYOUT_ID: &str = "album-layout-list";
const TOGGLE_MARGIN_RIGHT: f32 = 8.0;
const TRACK_PADDING: f32 = 3.0;
const SEGMENT_GAP: f32 = 2.0;
const SEGMENT_WIDTH: f32 = 36.0;
const SEGMENT_HEIGHT: f32 = 30.0;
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
    let segments = theme.segment_colors();
    let segment = |key, glyph: IconName, layout, label| {
        let active = layout == shell.settings.album_layout;
        let segment = hoverable(row(), &theme.palette)
            .key(key)
            .size(SEGMENT_WIDTH, SEGMENT_HEIGHT)
            .center()
            .radius(SEGMENT_HEIGHT / 2.0)
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .label(label)
            .help(label)
            .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.set_album_layout(layout, tx))
            .focusable(false)
            .child(icon(glyph.icon(), ICON_SIZE).color(theme.palette.text.into()));
        let segment = if active {
            outline_selected(
                segment
                    .fill(segments.selected.into())
                    .hover_fill(segments.selected.into()),
                &theme.palette,
            )
        } else if theme.palette.contrast.theme().is_some() {
            segment.border(theme.quiet_edge_width(), Color::TRANSPARENT)
        } else {
            segment
        };
        button_press(segment)
    };
    Some(
        row()
            .key(TOGGLE_ID)
            .transition(Transition::none())
            .mount_whole()
            .padding(TRACK_PADDING)
            .gap(SEGMENT_GAP)
            .mr(TOGGLE_MARGIN_RIGHT)
            .shrink_by(0.0)
            .radius(SEGMENT_HEIGHT / 2.0 + TRACK_PADDING)
            .fill(segments.track.into())
            .child(segment(
                GRID_LAYOUT_ID,
                IconName::GridView,
                AlbumLayout::Grid,
                "Grid view",
            ))
            .child(segment(
                LIST_LAYOUT_ID,
                IconName::ListView,
                AlbumLayout::List,
                "List view",
            )),
    )
}
