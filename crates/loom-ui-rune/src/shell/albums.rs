mod list;
mod shuffle;
pub(super) mod sort;

use std::collections::HashSet;
use std::ops::Range;

use loom_domain::{Album, AlbumLayout};
use rune::{
    Cursor, Cx, El, GrowthSpec, ScrollSpec, Spring, TextDecoration, Transition, col, el, row, text,
};

use super::album_tile::{COLUMN_GAP, PAGE_PADDING, ROW_GAP, album_grid_layout};
use super::library::{AlbumList, AlbumLoad, AlbumSlot, Browser, PageId};
use super::{PageScroll, Shell};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, AlbumSubtitle, CoverArea, MenuTarget, Palette, Tile, TileStyle};

const GRID_KEY: &str = "album-grid";
const LIST_KEY: &str = "album-list";
const HEADER_GAP: f32 = 4.0;
pub(super) const HEADER_BOTTOM: f32 = 24.0;
const HEADER_ACTIONS_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 14.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const LOADING: &str = "Loading albums…";
const FAILED: &str = "Couldn't load the albums from the server.";

#[derive(Clone, Copy)]
struct Location {
    slot: AlbumSlot,
    page: PageId,
}

impl Location {
    fn album(self, shell: &Shell, index: usize) -> Option<&Album> {
        shell
            .browser()?
            .album_list(self.slot, self.page)?
            .albums
            .get(index)
    }

    fn show_covers(self, shell: &mut Shell, range: Range<usize>, area: CoverArea) {
        if shell.shown_page_id() != Some(self.page) {
            return;
        }
        let Some(browser) = shell.browser_mut() else {
            return;
        };
        let Some(list) = browser.album_list(self.slot, self.page) else {
            return;
        };
        let visible: HashSet<_> = list
            .albums
            .get(range)
            .into_iter()
            .flatten()
            .filter_map(|album| album.cover_art.clone())
            .collect();
        browser.covers.show(area, visible);
    }
}

#[derive(Clone, Copy)]
pub(super) struct Listing<'a> {
    pub slot: AlbumSlot,
    pub page: PageId,
    pub scroll: &'a PageScroll,
    pub title: &'a str,
    pub layout: AlbumLayout,
    pub list: &'a AlbumList,
}

pub(super) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme, shown: Listing<'_>) -> El {
    let palette = theme.palette;
    let scale = cx.env().scale;
    let style = TileStyle {
        palette,
        scale,
        reduced_motion: cx.is_reduced_motion(),
    };
    let width = cx.window_width();
    let location = Location {
        slot: shown.slot,
        page: shown.page,
    };
    let count = shown.list.albums.len();
    let revision = shown.list.revision;
    let area = cover_area(shown.layout, shown.page);
    let rows = col()
        .w_full()
        .growth(GrowthSpec::default())
        .no_scroll_anchor()
        .transition(Transition::none())
        .mount_whole();
    let (rows, columns) = match shown.layout {
        AlbumLayout::Grid => {
            let (columns, card_width) = album_grid_layout(width);
            let columns = usize::from(columns);
            let height = style.height(card_width) + ROW_GAP;
            let rows = rows
                .key(GRID_KEY)
                .virtual_rows(
                    count.div_ceil(columns),
                    height,
                    move |_: &Shell, index| {
                        format!("album-grid-row-{revision}-{columns}-{index}").into()
                    },
                    move |shell, index| {
                        render_grid_row(
                            shell,
                            location,
                            index * columns..(index + 1) * columns,
                            &style,
                            card_width,
                        )
                    },
                )
                .virtual_row_heights(move |_: &Shell, _| height)
                .virtual_rows_version((revision, columns));
            (rows, columns)
        }
        AlbumLayout::List => {
            let rows = rows
                .key(LIST_KEY)
                .virtual_rows(
                    count,
                    list::ROW_HEIGHT,
                    move |_: &Shell, index| format!("album-list-row-{revision}-{index}").into(),
                    move |shell, index| list::render_row(shell, location, index, &style),
                )
                .virtual_row_heights(move |_: &Shell, _| list::ROW_HEIGHT)
                .virtual_rows_version(revision);
            (rows, 1)
        }
    };
    let rows = rows
        .on_visible_rows(move |shell, visible: Range<usize>| {
            location.show_covers(
                shell,
                visible.start * columns..(visible.end * columns).min(count),
                area,
            );
            false
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.hide(area);
            }
        });
    let viewport = shown.scroll.attach(
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .mount_whole()
            .child(rows),
    );

    col()
        .w_full()
        .h_full()
        .px(PAGE_PADDING)
        .pt(PAGE_PADDING)
        .fill(palette.surface.into())
        .child(header(shell, cx, theme, shown, scale))
        .child(viewport)
}

fn cover_area(layout: AlbumLayout, page: PageId) -> CoverArea {
    let name = match layout {
        AlbumLayout::Grid => GRID_KEY,
        AlbumLayout::List => LIST_KEY,
    };
    CoverArea::owned(name, page.value())
}

fn header(
    shell: &Shell,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    shown: Listing<'_>,
    scale: f32,
) -> El {
    let mut header = row()
        .w_full()
        .items_end()
        .justify_between()
        .pb(HEADER_BOTTOM)
        .child(heading(
            shown.title,
            subtitle(shown.list),
            &theme.palette,
            scale,
        ));
    if shown.slot != AlbumSlot::Filtered {
        header = header.child(actions(shell, cx, theme));
    }
    header
}

fn actions(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme) -> El {
    row()
        .gap(HEADER_ACTIONS_GAP)
        .items_center()
        .child(shuffle::button(cx, &theme.palette))
        .child(sort::button(
            shell.settings.album_sort,
            &theme.palette,
            cx.env().scale,
        ))
}

fn subtitle(list: &AlbumList) -> &str {
    match list.load {
        AlbumLoad::Failed => FAILED,
        AlbumLoad::Loading if list.albums.is_empty() => LOADING,
        AlbumLoad::Loading | AlbumLoad::Complete => &list.count_label,
    }
}

pub(super) fn heading(title: &str, subtitle: &str, palette: &Palette, scale: f32) -> El {
    let title_style = gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale);
    let subtitle_style = gpui_text_style(SUBTITLE_SIZE, SUBTITLE_WEIGHT, scale);
    col()
        .gap(HEADER_GAP)
        .child(
            text(title.to_owned())
                .wrap()
                .font(title_style)
                .color(palette.text.into()),
        )
        .child(
            text(subtitle.to_owned())
                .wrap()
                .min_h(subtitle_style.line_px())
                .font(subtitle_style)
                .color(palette.muted_text.into()),
        )
}

fn render_grid_row(
    shell: &Shell,
    location: Location,
    range: Range<usize>,
    style: &TileStyle,
    width: f32,
) -> El {
    let Some(browser) = shell.browser() else {
        return el();
    };
    let cards = range.filter_map(|index| {
        let album = location.album(shell, index)?;
        let tile = Tile::album(album, AlbumSubtitle::Artist, cover(browser, album));
        let subtitle = style.subtitle(&tile.subtitle);
        let artist_line = if let Some(artist) = album.artists.primary_id() {
            let artist = artist.clone();
            col()
                .key("album-card-artist")
                .hover_group_pointer()
                .child(subtitle.group_opacity(1.0, 0.0))
                .child(
                    style
                        .subtitle(&tile.subtitle)
                        .pin(Some(0.0), Some(0.0), Some(0.0), None)
                        .text_decoration(TextDecoration::underline(0..tile.subtitle.len()))
                        .group_opacity(0.0, 1.0),
                )
                .cursor(Cursor::Pointer)
                .on_press(move |shell: &mut Shell| shell.open_artist(artist.clone()))
                .focusable(false)
        } else {
            subtitle
        };
        let id = album.id.clone();
        let card = tile
            .render_with_subtitle(width, style, artist_line)
            .key(id.as_ref())
            .on_press(move |shell: &mut Shell| shell.open_album(id.clone()))
            .focusable(false);
        Some(with_menu(card, album))
    });
    row()
        .w_full()
        .h(style.height(width) + ROW_GAP)
        .items_start()
        .gap(COLUMN_GAP)
        .pb(ROW_GAP)
        .motion(Spring::NONE)
        .children(cards)
}

fn with_menu(card: El, album: &Album) -> El {
    let target = MenuTarget::Album(Box::new(album.clone()));
    card.on_secondary_press(move |shell: &mut Shell, point, tx| {
        shell.open_action_menu(target.clone(), (point.x, point.y), tx);
    })
}

fn cover<'a>(browser: &'a Browser, album: &Album) -> Option<&'a rune::Image> {
    browser.covers.image(album.cover_art.as_ref()?)
}
