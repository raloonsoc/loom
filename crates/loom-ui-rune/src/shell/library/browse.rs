use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use loom_domain::{Decade, Genre};
use rune::{Color, Cursor, Cx, El, GrowthSpec, ScrollSpec, Spring, col, row, text};

use super::{AlbumFilter, AlbumLoad, Browser};
use crate::background::{Change, Task};
use crate::shell::album_tile::{COLUMN_GAP, PAGE_PADDING, ROW_GAP, grid_layout};
use crate::shell::albums::{HEADER_BOTTOM, heading};
use crate::shell::{LibraryView, PageScroll, Shell};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, status_text};

const GENRES_TASK: &str = "loom-genres";
const MIN_TILE_WIDTH: f32 = 200.0;
const TILE_ASPECT: f32 = 0.56;
const TILE_RADIUS: f32 = 10.0;
const TILE_PADDING: f32 = 16.0;
const TITLE_SIZE: f32 = 20.0;
const TITLE_WEIGHT: f32 = 700.0;
const TITLE_LINES: usize = 2;
const DETAIL_SIZE: f32 = 13.0;
const DETAIL_WEIGHT: f32 = 400.0;
const GRADIENT_ANGLE: f32 = 135.0;
const HOVER_OPACITY: f32 = 0.88;
const HASH_MULTIPLIER: usize = 31;
const TILE_DETAIL_TEXT: u32 = 0xffff_ffcc;
const TILE_COLORS: [(u32, u32); 12] = [
    (0x007b_8cff, 0x004b_4fd8),
    (0x002f_6f86, 0x0016_3847),
    (0x00f2_895c, 0x00c2_452f),
    (0x005f_6b7a, 0x002b_323d),
    (0x00b0_7ad8, 0x006a_45b8),
    (0x003a_a0e0, 0x001f_63b8),
    (0x002f_b381, 0x0013_775a),
    (0x008f_3ff0, 0x004a_14b0),
    (0x00f0_567a, 0x00b0_244f),
    (0x00e8_a020, 0x00b8_6a10),
    (0x0045_454c, 0x0020_2024),
    (0x005a_9e1a, 0x002f_6610),
];

#[derive(Default)]
pub(in crate::shell) struct Genres {
    state: GenreLoad,
    task: Option<Task>,
}

#[derive(Default)]
enum GenreLoad {
    #[default]
    Loading,
    Ready(Vec<Genre>),
    Failed,
}

impl Shell {
    pub(in crate::shell) fn load_genres(&mut self) {
        let Some(browser) = self.browser() else {
            return;
        };
        let owner = browser.id;
        let library = Arc::clone(&browser.library);
        let scheduled = self.background.run(
            GENRES_TASK,
            move || library.genres(),
            move |shell, result, _| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.genres.task = None;
                match result {
                    Ok(genres) => browser.genres.state = GenreLoad::Ready(genres),
                    Err(error) => {
                        tracing::warn!(%error, "could not load the genres");
                        browser.genres.fail();
                    }
                }
                Change::Visible
            },
        );
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        match scheduled {
            Ok(task) => browser.genres.task = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading genres");
                browser.genres.fail();
            }
        }
    }
}

impl Genres {
    fn fail(&mut self) {
        if !matches!(self.state, GenreLoad::Ready(_)) {
            self.state = GenreLoad::Failed;
        }
    }

    fn tiles(&self) -> Result<Vec<BrowseTile>, &'static str> {
        match &self.state {
            GenreLoad::Loading => Err("Loading genres…"),
            GenreLoad::Failed => Err("Couldn't load the genres from the server."),
            GenreLoad::Ready(genres) if genres.is_empty() => Err("This server has no genres."),
            GenreLoad::Ready(genres) => Ok(genres
                .iter()
                .map(|genre| {
                    BrowseTile::new(
                        AlbumFilter::Genre(genre.name.clone()),
                        genre
                            .album_count
                            .and_then(|count| usize::try_from(count).ok()),
                    )
                })
                .collect()),
        }
    }
}

struct BrowseTile {
    filter: AlbumFilter,
    title: String,
    detail: String,
}

impl BrowseTile {
    fn new(filter: AlbumFilter, count: Option<usize>) -> Self {
        Self {
            title: filter.title(),
            detail: count.map_or_else(String::new, |count| counted(count, "album", "albums")),
            filter,
        }
    }

    fn render(&self, width: f32, scale: f32) -> El {
        let filter = self.filter.clone();
        let hash = self.title.bytes().fold(0_usize, |hash, byte| {
            hash.wrapping_mul(HASH_MULTIPLIER)
                .wrapping_add(usize::from(byte))
        });
        let (start, end) = TILE_COLORS[hash % TILE_COLORS.len()];
        let body = col()
            .size(width, width * TILE_ASPECT)
            .shrink_by(0.0)
            .padding(TILE_PADDING)
            .justify_between()
            .radius(TILE_RADIUS)
            .motion(Spring::NONE)
            .linear_gradient(
                GRADIENT_ANGLE.to_radians(),
                [(0.0, Color::srgb(start)), (1.0, Color::srgb(end))],
            )
            .group_opacity(1.0, HOVER_OPACITY)
            .child(
                text(self.title.clone())
                    .w_full()
                    .wrap()
                    .max_lines(TITLE_LINES)
                    .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                    .color(Color::WHITE),
            )
            .child(
                text(self.detail.clone())
                    .font(gpui_text_style(DETAIL_SIZE, DETAIL_WEIGHT, scale))
                    .color(Color::srgba(TILE_DETAIL_TEXT)),
            );
        col()
            .key(self.title.as_str())
            .shrink_by(0.0)
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .on_press(move |shell: &mut Shell| shell.open_album_filter(filter.clone()))
            .focusable(false)
            .child(body)
    }
}

fn counted(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

fn decades(browser: &Browser) -> Result<Vec<BrowseTile>, &'static str> {
    let list = browser
        .view_page(LibraryView::Albums)
        .and_then(|page| page.albums.as_ref());
    let Some(list) = list else {
        return Err("Loading albums…");
    };
    if list.load == AlbumLoad::Failed {
        return Err("Couldn't load the albums from the server.");
    }
    let mut counts = BTreeMap::<Decade, usize>::new();
    for year in list.albums.iter().filter_map(|album| album.year) {
        *counts.entry(Decade::containing(year)).or_default() += 1;
    }
    if counts.is_empty() {
        return Err(match list.load {
            AlbumLoad::Loading => "Loading albums…",
            AlbumLoad::Complete | AlbumLoad::Failed => "No album has a release year.",
        });
    }
    Ok(counts
        .into_iter()
        .rev()
        .map(|(decade, count)| BrowseTile::new(AlbumFilter::Decade(decade), Some(count)))
        .collect())
}

pub(super) fn render(
    browser: &Browser,
    view: LibraryView,
    scroll: &PageScroll,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
) -> El {
    let scale = cx.env().scale;
    let palette = &theme.palette;
    let (result, one, many) = if view == LibraryView::Years {
        (decades(browser), "decade", "decades")
    } else {
        (browser.genres.tiles(), "genre", "genres")
    };
    let (summary, body) = match result {
        Ok(tiles) => (
            counted(tiles.len(), one, many),
            grid(tiles, scroll, cx.window_width(), scale),
        ),
        Err(message) => (String::new(), status_text(message, palette, scale)),
    };
    col()
        .w_full()
        .h_full()
        .px(PAGE_PADDING)
        .pt(PAGE_PADDING)
        .fill(palette.surface.into())
        .child(heading(view.label(), &summary, palette, scale).pb(HEADER_BOTTOM))
        .child(body)
}

fn grid(tiles: Vec<BrowseTile>, scroll: &PageScroll, width: f32, scale: f32) -> El {
    let (columns, width) = grid_layout(width, MIN_TILE_WIDTH);
    let columns = usize::from(columns);
    let rows = tiles.len().div_ceil(columns);
    let height = width * TILE_ASPECT + ROW_GAP;
    let viewport = col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
        .mount_whole()
        .child(
            col()
                .w_full()
                .growth(GrowthSpec::default())
                .no_scroll_anchor()
                .virtual_rows(
                    rows,
                    height,
                    |_: &Shell, index| Cow::Owned(format!("filter-row-{index}")),
                    move |_: &Shell, index| {
                        let start = index * columns;
                        let end = (start + columns).min(tiles.len());
                        row()
                            .w_full()
                            .h(height)
                            .gap(COLUMN_GAP)
                            .pb(ROW_GAP)
                            .items_start()
                            .children(
                                tiles[start..end]
                                    .iter()
                                    .map(|tile| tile.render(width, scale)),
                            )
                    },
                )
                .virtual_row_heights(move |_: &Shell, _| height),
        );
    scroll.attach(viewport)
}
