use std::borrow::Cow;
use std::cell::Cell;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use loom_domain::{Artist, ArtistId};
use rune::{Cx, El, GrowthSpec, ScrollSpec, Spring, Transition, col, row};

use super::album_tile::{COLUMN_GAP, ROW_GAP, Tile, TileStyle, grid_layout};
use super::chrome::PAGE_BOTTOM;
use super::library::Browser;
use super::page_heading::{headed_page, heading};
use super::page_scroll::Rows;
use super::{LibraryView, Shell};
use crate::background::{Change, Task};
use crate::kept_library::from_one_folder;
use crate::visual::fade_edges;
use crate::{ActiveTheme, CoverArea, status_text};

const ARTISTS_TASK: &str = "loom-artists";
const GRID_KEY: &str = "artist-grid";
const ROW_KEY_PREFIX: &str = "artist-grid-row";
const TILE_KEY_PREFIX: &str = "artist-tile";
const TITLE: &str = "Artists";
const LOADING_LABEL: &str = "Loading artists…";
const FAILED_LABEL: &str = "Couldn't load the artists from the server.";
const EMPTY_LABEL: &str = "This server has no artists.";
const ARTIST_NOUNS: (&str, &str) = ("artist", "artists");
const MIN_TILE_WIDTH: f32 = 160.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ArtistLoad {
    #[default]
    Loading,
    Ready,
    Failed,
}

#[derive(Default)]
pub(in crate::shell) struct ArtistGrid {
    artists: Vec<Artist>,
    load: ArtistLoad,
    revision: u64,
    rows: Cell<Option<Rows>>,
    task: Option<Task>,
}

impl ArtistGrid {
    pub(in crate::shell) fn restore(&mut self, artists: Vec<Artist>) {
        self.artists = artists;
        self.load = ArtistLoad::Ready;
        self.revision += 1;
    }

    pub(in crate::shell) fn find(&self, id: &ArtistId) -> Option<&Artist> {
        self.artists.iter().find(|artist| artist.id == *id)
    }

    pub(in crate::shell) fn fail(&mut self) {
        if self.load != ArtistLoad::Ready {
            self.load = ArtistLoad::Failed;
        }
    }

    fn status(&self) -> Option<&'static str> {
        match (self.load, self.artists.is_empty()) {
            (ArtistLoad::Ready, false) => None,
            (ArtistLoad::Loading, _) => Some(LOADING_LABEL),
            (ArtistLoad::Failed, _) => Some(FAILED_LABEL),
            (ArtistLoad::Ready, true) => Some(EMPTY_LABEL),
        }
    }

    fn subtitle(&self) -> String {
        if self.status().is_some() {
            return String::new();
        }
        let count = self.artists.len();
        let noun = if count == 1 {
            ARTIST_NOUNS.0
        } else {
            ARTIST_NOUNS.1
        };
        format!("{count} {noun}")
    }
}

impl Shell {
    pub(in crate::shell) fn load_artists(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let Some(kept) = self.browser().map(|browser| browser.kept.clone()) else {
            return;
        };
        let scheduled = self.background.run(
            ARTISTS_TASK,
            move || {
                from_one_folder(
                    library.as_ref(),
                    || library.artists(),
                    |folder, artists| kept.keep_artists(folder, artists),
                )
            },
            move |shell, result, tx| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.artists.task = None;
                match result {
                    Ok(artists) => {
                        let grid = &mut browser.artists;
                        if grid.load == ArtistLoad::Ready && artists == grid.artists {
                            return Change::Silent;
                        }
                        let ids = |artists: &[Artist]| -> Vec<_> {
                            artists.iter().map(|artist| artist.id.clone()).collect()
                        };
                        if let Some(page) = browser.views.get(LibraryView::Artists) {
                            let (before, after) = (ids(&grid.artists), ids(&artists));
                            page.scroll.keep_place(grid.rows.get(), &before, &after, tx);
                        }
                        grid.restore(artists);
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not load the artists");
                        browser.artists.fail();
                    }
                }
                Change::Visible
            },
        );
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        match scheduled {
            Ok(task) => browser.artists.task = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the artists");
                browser.artists.fail();
            }
        }
    }
}

pub(super) fn render(
    browser: &Browser,
    view: LibraryView,
    page_width: f32,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
) -> El {
    if browser.view_page(view).is_none() {
        return rune::el();
    }
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let style = TileStyle {
        palette: *palette,
        scale,
        reduced_motion: cx.is_reduced_motion(),
    };
    let grid = &browser.artists;
    let header = heading(TITLE, &grid.subtitle(), palette, scale);
    let body = match grid.status() {
        Some(message) => status_text(message, palette, scale),
        None => grid_body(browser, view, page_width, &style),
    };
    headed_page(header, body)
}

fn grid_body(browser: &Browser, view: LibraryView, page_width: f32, style: &TileStyle) -> El {
    let Some(page) = browser.view_page(view) else {
        return rune::el();
    };
    let (page_id, scroll) = (page.id, &page.scroll);
    let area = CoverArea::owned(GRID_KEY, page_id.value());
    let style = *style;
    let (columns, width) = grid_layout(page_width, MIN_TILE_WIDTH);
    let columns = usize::from(columns);
    let count = browser.artists.artists.len();
    let revision = browser.artists.revision;
    let height = style.height(width) + ROW_GAP;
    browser.artists.rows.set(Some(Rows { columns, height }));
    let rows = col()
        .w_full()
        .growth(GrowthSpec::default())
        .no_scroll_anchor()
        .transition(Transition::none())
        .mount_whole()
        .key(GRID_KEY)
        .virtual_rows(
            count.div_ceil(columns),
            height,
            move |_: &Shell, index| {
                Cow::Owned(format!("{ROW_KEY_PREFIX}-{revision}-{columns}-{index}"))
            },
            move |shell: &Shell, index| {
                render_row(shell, index * columns..(index + 1) * columns, &style, width)
            },
        )
        .virtual_row_heights(move |_: &Shell, _| height)
        .virtual_rows_version((revision, columns))
        .on_visible_rows(move |shell: &mut Shell, visible: Range<usize>| {
            if shell.shown_page_id() != Some(page_id) {
                return false;
            }
            let Some(browser) = shell.browser_mut() else {
                return false;
            };
            let range = visible.start * columns..(visible.end * columns).min(count);
            let visible_ids: HashSet<_> = browser
                .artists
                .artists
                .get(range)
                .into_iter()
                .flatten()
                .filter_map(|artist| artist.cover_art.clone())
                .collect();
            browser.covers.show(area, visible_ids);
            false
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.hide(area);
            }
        });
    let viewport = fade_edges(
        &style.palette,
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .mount_whole()
            .pb(PAGE_BOTTOM)
            .child(rows),
    );
    scroll.attach(viewport)
}

fn render_row(shell: &Shell, range: Range<usize>, style: &TileStyle, width: f32) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let tiles = range.filter_map(|index| {
        let artist = browser.artists.artists.get(index)?;
        let cover = artist
            .cover_art
            .as_ref()
            .and_then(|id| browser.covers.image(id));
        let id = artist.id.clone();
        Some(
            Tile::artist(artist, cover)
                .render(width, style, move |shell: &mut Shell, _| {
                    shell.open_artist(id.clone());
                })
                .key(format!("{TILE_KEY_PREFIX}-{index}")),
        )
    });
    row()
        .w_full()
        .h(style.height(width) + ROW_GAP)
        .items_start()
        .gap(COLUMN_GAP)
        .pb(ROW_GAP)
        .motion(Spring::NONE)
        .children(tiles)
}

#[cfg(test)]
mod tests;
