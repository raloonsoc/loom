mod grid;
mod header;
mod list;
mod shuffle;
pub(super) mod sort;

use std::collections::HashSet;
use std::ops::Range;

use loom_domain::{Album, AlbumId, AlbumLayout, PlaybackState};
use rune::{Cx, El, GrowthSpec, ScrollSpec, Transition, col};

use super::album_tile::{ROW_GAP, album_grid_layout};
use super::chrome::PAGE_BOTTOM;
use super::cover_marks::PlayingNow;
use super::library::{AlbumList, AlbumSlot, Browser, PageId};
use super::page_heading::headed_page;
use super::page_scroll::Rows;
use super::{PageScroll, Shell};
use crate::visual::{fade_edges, playing_heights};
use crate::{ActiveTheme, CoverArea, MenuTarget, Palette, TileStyle};

const GRID_KEY: &str = "album-grid";
const LIST_KEY: &str = "album-list";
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

    fn show_covers(
        self,
        shell: &mut Shell,
        range: Range<usize>,
        area: CoverArea,
        animated_album: Option<&AlbumId>,
    ) -> bool {
        if shell.shown_page_id() != Some(self.page) {
            return false;
        }
        let Some(browser) = shell.browser_mut() else {
            return false;
        };
        let Some(list) = browser.album_list(self.slot, self.page) else {
            return false;
        };
        let previous = list.visible_albums.replace(range.clone());
        let animate = animated_album.is_some_and(|album| {
            visible_album(&list.albums, &previous, album)
                != visible_album(&list.albums, &range, album)
        });
        let visible: HashSet<_> = list
            .albums
            .get(range)
            .into_iter()
            .flatten()
            .filter_map(|album| album.cover_art.clone())
            .collect();
        browser.covers.show(area, visible);
        animate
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

fn viewport(rows: El, palette: &Palette) -> El {
    fade_edges(
        palette,
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .mount_whole()
            .pb(PAGE_BOTTOM)
            .child(rows),
    )
}

pub(super) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme, shown: Listing<'_>) -> El {
    let palette = theme.palette;
    let scale = cx.env().scale;
    let style = TileStyle {
        palette,
        scale,
        reduced_motion: cx.is_reduced_motion(),
    };
    let width = shell.page_width(cx);
    let location = Location {
        slot: shown.slot,
        page: shown.page,
    };
    let count = shown.list.albums.len();
    let revision = shown.list.revision;
    let area = cover_area(shown.layout, shown.page);
    let animated_album = animated_playing_album(shell, cx);
    let playing = playing_album(shell, cx, shown.list, animated_album.as_ref());
    let rows = col()
        .w_full()
        .growth(GrowthSpec::default())
        .no_scroll_anchor()
        .transition(Transition::none())
        .mount_whole();
    let (rows, columns, height) = match shown.layout {
        AlbumLayout::Grid => {
            let (columns, card_width) = album_grid_layout(width);
            let columns = usize::from(columns);
            let height = style.height(card_width) + ROW_GAP;
            let playing = playing.clone();
            let rows = rows
                .key(GRID_KEY)
                .virtual_rows(
                    count.div_ceil(columns),
                    height,
                    move |_: &Shell, index| {
                        format!("album-grid-row-{revision}-{columns}-{index}").into()
                    },
                    move |shell, index| {
                        grid::render_row(
                            shell,
                            location,
                            index * columns..(index + 1) * columns,
                            &style,
                            card_width,
                            playing.as_ref(),
                        )
                    },
                )
                .virtual_row_heights(move |_: &Shell, _| height)
                .virtual_rows_version((revision, columns));
            (rows, columns, height)
        }
        AlbumLayout::List => {
            let playing = playing.clone();
            let rows = rows
                .key(LIST_KEY)
                .virtual_rows(
                    count,
                    list::ROW_HEIGHT,
                    move |_: &Shell, index| format!("album-list-row-{revision}-{index}").into(),
                    move |shell, index| {
                        list::render_row(shell, location, index, &style, playing.as_ref())
                    },
                )
                .virtual_row_heights(move |_: &Shell, _| list::ROW_HEIGHT)
                .virtual_rows_version(revision);
            (rows, 1, list::ROW_HEIGHT)
        }
    };
    shown.list.rows.set(Some(Rows { columns, height }));
    let rows = rows
        .on_visible_rows(move |shell, visible: Range<usize>| {
            location.show_covers(
                shell,
                visible.start * columns..(visible.end * columns).min(count),
                area,
                animated_album.as_ref(),
            )
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.hide(area);
            }
        });
    let viewport = shown.scroll.attach(viewport(rows, &style.palette));

    headed_page(header::render(shell, theme, shown, scale), viewport)
}

fn animated_playing_album(shell: &Shell, cx: &Cx<Shell>) -> Option<AlbumId> {
    shell
        .now_playing_album()
        .filter(|(_, state)| {
            *state == PlaybackState::Playing && cx.window_focused() && !cx.is_reduced_motion()
        })
        .map(|(album, _)| album)
}

fn playing_album(
    shell: &Shell,
    cx: &Cx<Shell>,
    list: &AlbumList,
    animated_album: Option<&AlbumId>,
) -> Option<PlayingAlbum> {
    let (album, state) = shell.now_playing_album()?;
    if !list.albums.iter().any(|shown| shown.id == album) {
        return None;
    }
    let state = if animated_album.is_some()
        && !visible_album(&list.albums, &list.visible_albums.borrow(), &album)
    {
        PlaybackState::Paused
    } else {
        state
    };
    Some((album, state, playing_heights(state, cx)))
}

fn visible_album(albums: &[Album], rows: &Range<usize>, playing: &AlbumId) -> bool {
    albums[rows.start.min(albums.len())..rows.end.min(albums.len())]
        .iter()
        .any(|album| &album.id == playing)
}

fn cover_area(layout: AlbumLayout, page: PageId) -> CoverArea {
    let name = match layout {
        AlbumLayout::Grid => GRID_KEY,
        AlbumLayout::List => LIST_KEY,
    };
    CoverArea::owned(name, page.value())
}

type PlayingAlbum = (AlbumId, PlaybackState, [f32; 3]);

fn album_playing_state(playing: Option<&PlayingAlbum>, album: &Album) -> Option<PlayingNow> {
    let (id, state, heights) = playing?;
    (id == &album.id).then_some((*state, *heights))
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
