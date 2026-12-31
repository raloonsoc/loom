use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

use loom_domain::{Album, Decade, Genre};
use rune::{Cursor, Cx, El, GrowthSpec, ScrollSpec, Spring, col, row, text};

use super::{AlbumFilter, AlbumList, AlbumLoad, Browser};
use crate::background::{Change, Task};
use crate::shell::album_tile::{COLUMN_GAP, PAGE_PADDING, ROW_GAP, grid_layout};
use crate::shell::albums::{HEADER_BOTTOM, heading};
use crate::shell::chrome::PAGE_BOTTOM;
use crate::shell::{LibraryView, PageScroll, Shell};
use crate::theme::{WHITE, gpui_text_style, hex, readable_under_white};
use crate::visual::fade_edges;
use crate::visual::surface_press;
use crate::{ActiveTheme, ContrastLevel, Palette, Rgba, status_text};

const GENRES_TASK: &str = "loom-genres";
const GENRES_TITLE: &str = "Genres";
const DECADES_TITLE: &str = "Years";
const GENRES_LOADING: &str = "Loading genres…";
const GENRES_FAILED: &str = "Couldn't load the genres from the server.";
const GENRES_EMPTY: &str = "This server has no genres.";
const DECADES_LOADING: &str = "Loading albums…";
const DECADES_FAILED: &str = "Couldn't load the albums from the server.";
const DECADES_EMPTY: &str = "No album has a release year.";
const GENRE_NOUNS: (&str, &str) = ("genre", "genres");
const DECADE_NOUNS: (&str, &str) = ("decade", "decades");
const ALBUM_NOUNS: (&str, &str) = ("album", "albums");
const MIN_TILE_WIDTH: f32 = 200.0;
const TILE_ASPECT: f32 = 0.56;
const TILE_BORDER: f32 = 1.0;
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
const TILE_DETAIL_TEXT: Rgba = hex(0xffff_ffcc);
const TILE_ALPHA_BITS: u32 = 8;
const TILE_OPAQUE: u32 = 0xff;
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
    Ready(Arc<[BrowseTile]>),
    Failed,
}

#[derive(Default)]
pub(super) struct Decades {
    seen_revision: Option<u64>,
    tiles: Arc<[BrowseTile]>,
    #[cfg(test)]
    scans: usize,
}

impl Decades {
    fn sync(&mut self, list: Option<&AlbumList>) {
        let Some(list) = list else {
            return;
        };
        if self.seen_revision == Some(list.revision) {
            return;
        }
        self.tiles = decade_tiles(&list.albums);
        self.seen_revision = Some(list.revision);
        #[cfg(test)]
        {
            self.scans += 1;
        }
    }
}

impl Browser {
    pub(in crate::shell) fn sync_decades(&mut self) {
        let Self { views, decades, .. } = self;
        let list = views
            .get(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref());
        decades.sync(list);
    }

    #[cfg(test)]
    pub(super) fn decade_scans(&self) -> usize {
        self.decades.scans
    }

    fn decade_tiles(&self) -> Result<Arc<[BrowseTile]>, &'static str> {
        let Some(list) = self
            .view_page(LibraryView::Albums)
            .and_then(|page| page.albums.as_ref())
        else {
            return Err(DECADES_LOADING);
        };
        if list.load == AlbumLoad::Failed {
            return Err(DECADES_FAILED);
        }
        if self.decades.tiles.is_empty() {
            return Err(match list.load {
                AlbumLoad::Loading => DECADES_LOADING,
                AlbumLoad::Complete | AlbumLoad::Failed => DECADES_EMPTY,
            });
        }
        Ok(Arc::clone(&self.decades.tiles))
    }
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
                    Ok(genres) => browser.genres.state = GenreLoad::Ready(genre_tiles(&genres)),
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

    fn tiles(&self) -> Result<Arc<[BrowseTile]>, &'static str> {
        match &self.state {
            GenreLoad::Loading => Err(GENRES_LOADING),
            GenreLoad::Failed => Err(GENRES_FAILED),
            GenreLoad::Ready(tiles) if tiles.is_empty() => Err(GENRES_EMPTY),
            GenreLoad::Ready(tiles) => Ok(Arc::clone(tiles)),
        }
    }
}

fn genre_tiles(genres: &[Genre]) -> Arc<[BrowseTile]> {
    genres
        .iter()
        .map(|genre| {
            let count = genre
                .album_count
                .and_then(|count| usize::try_from(count).ok());
            BrowseTile::new(AlbumFilter::Genre(genre.name.clone()), count)
        })
        .collect()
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
            detail: count.map_or_else(String::new, |count| counted(count, ALBUM_NOUNS)),
            filter,
        }
    }

    fn render(&self, width: f32, contrast: ContrastLevel, scale: f32) -> El {
        let filter = self.filter.clone();
        let look = TileLook::new(tile_colors(&self.title), contrast);
        let body = col()
            .size(width, width * TILE_ASPECT)
            .shrink_by(0.0)
            .padding(TILE_PADDING)
            .justify_between()
            .radius(TILE_RADIUS)
            .motion(Spring::NONE)
            .linear_gradient(
                GRADIENT_ANGLE.to_radians(),
                [(0.0, look.start.into()), (1.0, look.end.into())],
            )
            .group_opacity(1.0, look.hover_opacity);
        let body = match look.border {
            Some((resting, hovered)) => body
                .border(TILE_BORDER, resting.into())
                .group_border(hovered.into()),
            None => body,
        }
        .child(
            text(self.title.clone())
                .w_full()
                .wrap()
                .max_lines(TITLE_LINES)
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                .color(look.title.into()),
        )
        .child(
            text(self.detail.clone())
                .font(gpui_text_style(DETAIL_SIZE, DETAIL_WEIGHT, scale))
                .color(look.detail.into()),
        );
        let card = col()
            .key(self.title.as_str())
            .shrink_by(0.0)
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .hover_group_pointer()
            .on_press(move |shell: &mut Shell| shell.open_album_filter(filter.clone()))
            .focusable(false)
            .child(body);
        surface_press(card)
    }
}

struct TileLook {
    start: Rgba,
    end: Rgba,
    title: Rgba,
    detail: Rgba,
    hover_opacity: f32,
    border: Option<(Rgba, Rgba)>,
}

impl TileLook {
    fn new((start, end): (u32, u32), contrast: ContrastLevel) -> Self {
        let [start, end] = [start, end].map(|color| hex((color << TILE_ALPHA_BITS) | TILE_OPAQUE));
        match contrast {
            ContrastLevel::Standard => {}
            ContrastLevel::Increased => {
                return Self {
                    start: readable_under_white(start),
                    end: readable_under_white(end),
                    title: WHITE,
                    detail: WHITE,
                    hover_opacity: 1.0,
                    border: None,
                };
            }
            ContrastLevel::Theme(theme) => {
                return Self {
                    start: theme.window,
                    end: theme.window,
                    title: theme.text,
                    detail: theme.text,
                    hover_opacity: 1.0,
                    border: Some((theme.text, theme.highlight)),
                };
            }
        }
        Self {
            start,
            end,
            title: WHITE,
            detail: TILE_DETAIL_TEXT,
            border: None,
            hover_opacity: HOVER_OPACITY,
        }
    }
}

fn tile_colors(title: &str) -> (u32, u32) {
    let hash = title.bytes().fold(0_usize, |hash, byte| {
        hash.wrapping_mul(HASH_MULTIPLIER)
            .wrapping_add(usize::from(byte))
    });
    TILE_COLORS[hash % TILE_COLORS.len()]
}

fn counted(count: usize, nouns: (&str, &str)) -> String {
    let (one, many) = nouns;
    format!("{count} {}", if count == 1 { one } else { many })
}

fn decade_tiles(albums: &[Album]) -> Arc<[BrowseTile]> {
    let mut counts = BTreeMap::<Decade, usize>::new();
    for year in albums.iter().filter_map(|album| album.year) {
        *counts.entry(Decade::containing(year)).or_default() += 1;
    }
    counts
        .into_iter()
        .rev()
        .map(|(decade, count)| BrowseTile::new(AlbumFilter::Decade(decade), Some(count)))
        .collect()
}

pub(super) fn render(
    browser: &Browser,
    view: LibraryView,
    scroll: &PageScroll,
    page_width: f32,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
) -> El {
    let scale = cx.env().scale;
    let palette = &theme.palette;
    let (result, nouns, title) = if view == LibraryView::Years {
        (browser.decade_tiles(), DECADE_NOUNS, DECADES_TITLE)
    } else {
        (browser.genres.tiles(), GENRE_NOUNS, GENRES_TITLE)
    };
    let (summary, body) = match result {
        Ok(tiles) => (
            counted(tiles.len(), nouns),
            grid(tiles, scroll, page_width, palette, scale),
        ),
        Err(message) => (String::new(), status_text(message, palette, scale)),
    };
    col()
        .w_full()
        .h_full()
        .px(PAGE_PADDING)
        .pt(PAGE_PADDING)
        .child(heading(title, &summary, palette, scale).pb(HEADER_BOTTOM))
        .child(body)
}

fn grid(
    tiles: Arc<[BrowseTile]>,
    scroll: &PageScroll,
    width: f32,
    palette: &Palette,
    scale: f32,
) -> El {
    let contrast = palette.contrast;
    let (columns, width) = grid_layout(width, MIN_TILE_WIDTH);
    let columns = usize::from(columns);
    let rows = tiles.len().div_ceil(columns);
    let height = width * TILE_ASPECT + ROW_GAP;
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .scroll(ScrollSpec::default())
            .mount_whole()
            .pb(PAGE_BOTTOM)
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
                                        .map(|tile| tile.render(width, contrast, scale)),
                                )
                        },
                    )
                    .virtual_row_heights(move |_: &Shell, _| height),
            ),
    );
    scroll.attach(viewport)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::{TILE_COLORS, TileLook, tile_colors};
    use crate::theme::WHITE;
    use crate::theme::contrast_samples::aquatic;
    use crate::{ContrastLevel, ContrastTheme, contrast};

    const READABLE: f32 = 7.0;

    #[test]
    fn tiles_keep_their_text_readable_with_increased_contrast() {
        for colors in TILE_COLORS {
            let look = TileLook::new(colors, ContrastLevel::Increased);
            for fill in [look.start, look.end] {
                assert!(contrast(WHITE, fill) >= READABLE);
                assert!(contrast(look.detail, fill) >= READABLE);
            }
            assert!((look.hover_opacity - 1.0).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn tiles_are_plain_with_a_border_in_a_contrast_theme() {
        let theme = ContrastTheme::from(aquatic());
        for colors in TILE_COLORS {
            let look = TileLook::new(colors, ContrastLevel::Theme(theme));
            assert_eq!([look.start, look.end], [theme.window; 2]);
            assert_eq!([look.title, look.detail], [theme.text; 2]);
            assert_eq!(look.border, Some((theme.text, theme.highlight)));
        }
    }

    #[test]
    fn tile_colors_are_stable_for_a_title_and_spread_across_titles() {
        assert_eq!(tile_colors("Ambient"), tile_colors("Ambient"));
        assert_eq!(tile_colors("1990s"), tile_colors("1990s"));
        let titles = [
            "Ambient",
            "Blues",
            "Classical",
            "Country",
            "Electronic",
            "Folk",
            "Funk",
            "Hip-Hop",
            "Indie",
            "Jazz",
            "Metal",
            "Pop",
            "Punk",
            "Reggae",
            "Rock",
            "Soul",
        ];
        let used: HashSet<_> = titles.into_iter().map(tile_colors).collect();
        assert!(
            used.len() >= TILE_COLORS.len() / 2,
            "expected varied tile colors, got {} distinct",
            used.len()
        );
        assert!(used.iter().all(|pair| TILE_COLORS.contains(pair)));
    }
}
