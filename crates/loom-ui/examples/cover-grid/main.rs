mod bench;
mod covers;
mod layout;
mod store;
#[cfg(test)]
mod tests;

use std::collections::HashSet;
use std::ops::Range;
use std::sync::{Arc, mpsc};
use std::time::Instant;

use rune::{App, AppSpec, GpuBudget, ImageCache, TextEdit, TextStyle, Tx, Waker};

use bench::{Bench, FrameSample};
use covers::cover_bank;
use layout::view;
use store::CoverStore;

const APP_TITLE: &str = "Cover grid";
const INITIAL_SIZE: (f32, f32) = (1280.0, 800.0);
const SCROLL_KEY: &str = "scroll";
const GRID_KEY: &str = "grid";
const FILTER_KEY: &str = "filter";
const FILTER_LABEL: &str = "Filter albums";
const FILTER_PLACEHOLDER: &str = "Filter by title or artist";
const FILTER_BAR_KEY: &str = "filter-bar";
const FILTER_WIDTH: f32 = 220.0;
const FILTER_HEIGHT: f32 = 32.0;
const FILTER_GAP: f32 = 16.0;
const FILTER_TEXT_SIZE: f32 = 14.0;
const FILTER_TEXT_WEIGHT: f32 = 400.0;
const FILTER_PADDING_X: f32 = 10.0;
const FILTER_RADIUS: f32 = 8.0;
const ALBUM_KEY_PREFIX: &str = "album-";
const ALBUM_COUNT: usize = 10_000;
const SIDEBAR_WIDTH: f32 = 232.0;
const PAGE_PADDING: f32 = 40.0;
const MIN_TILE_WIDTH: f32 = 160.0;
const ROW_GAP: f32 = 24.0;
const COLUMN_GAP: f32 = 20.0;
const MAX_COLUMNS: usize = 24;
const CARD_PADDING: f32 = 6.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_BORDER: f32 = 1.0;
const COVER_RADIUS: f32 = 8.0;
const CARD_TEXT_GAP: f32 = 2.0;
const COVER_TEXT_GAP: f32 = 8.0;
const NAME_SIZE: f32 = 14.0;
const NAME_WEIGHT: f32 = 500.0;
const SUBTITLE_SIZE: f32 = 13.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const LINE_HEIGHT_FACTOR: f32 = 1.25;
const COVER_RETAIN_LIMIT: usize = 128;
const COVER_MARGIN_ROWS: usize = 2;
const MIN_REFILTER_ALBUMS: usize = 4;
const BENCH_ENV: &str = "COVER_GRID_BENCH_SECS";
const BENCH_SPEED_ENV: &str = "COVER_GRID_BENCH_SPEED";
const GPU_RESIDENT_BUDGET_BYTES: u64 = 32 * 1024 * 1024;
const GPU_VOLATILE_BUDGET_BYTES: u64 = 32 * 1024 * 1024;
const TITLE_WORDS: [&str; 8] = [
    "Álbum", "Canción", "Ñandú", "日本", "Aurora", "Brisa", "Cielo", "Danza",
];
const ARTIST_WORDS: [&str; 8] = [
    "Élena",
    "Ñoño",
    "日本バンド",
    "Marea",
    "Sol",
    "Luna",
    "Río",
    "Norte",
];

const SURFACE: u32 = 0x000a_0d12;
const CARD_BACKGROUND: u32 = 0x0013_161c;
const CARD_BORDER_COLOR: u32 = 0x0024_2933;
const COVER_PLACEHOLDER: u32 = 0x001f_242e;
const TEXT_PRIMARY: u32 = 0x00e0_e6f0;
const TEXT_MUTED: u32 = 0x007a_8599;
const INPUT_BACKGROUND: u32 = 0x000f_1217;
const INPUT_BORDER: u32 = 0x002e_3340;

const NAME_STYLE: TextStyle = TextStyle::new(NAME_SIZE, NAME_WEIGHT);
const SUBTITLE_STYLE: TextStyle = TextStyle::new(SUBTITLE_SIZE, SUBTITLE_WEIGHT);
const FILTER_STYLE: TextStyle = TextStyle::new(FILTER_TEXT_SIZE, FILTER_TEXT_WEIGHT);

struct Album {
    title: String,
    artist: String,
    search: String,
    key: String,
}

impl Album {
    fn generate(index: usize) -> Self {
        let title_word = TITLE_WORDS[index % TITLE_WORDS.len()];
        let artist_word = ARTIST_WORDS[(index + index / TITLE_WORDS.len()) % ARTIST_WORDS.len()];
        let title = format!("{title_word} {}", index + 1);
        let artist = format!("{artist_word} {}", index % ARTIST_WORDS.len() + 1);
        let search = format!("{}\n{}", title.to_lowercase(), artist.to_lowercase());
        let key = format!("{ALBUM_KEY_PREFIX}{index}");
        Self {
            title,
            artist,
            search,
            key,
        }
    }
}

struct Grid {
    albums: Vec<Album>,
    shown: Vec<usize>,
    shown_version: u64,
    filter: TextEdit,
    cover_images: Arc<[Arc<[u8]>]>,
    cache: Option<ImageCache>,
    retained: CoverStore,
    visible_albums: Range<usize>,
    columns: usize,
    cover_pt: f32,
    scale: f32,
    scroll_max: f32,
    bench: Bench,
}

impl Grid {
    fn new(album_count: usize, covers: Arc<[Arc<[u8]>]>, bench: Bench) -> Self {
        let albums: Vec<Album> = (0..album_count).map(Album::generate).collect();
        let shown: Vec<usize> = (0..albums.len()).collect();
        Self {
            albums,
            shown,
            shown_version: 0,
            filter: TextEdit::default(),
            cover_images: covers,
            cache: None,
            retained: CoverStore::new(),
            visible_albums: 0..0,
            columns: 1,
            cover_pt: 0.0,
            scale: 1.0,
            scroll_max: 0.0,
            bench,
        }
    }

    fn attach_waker(&mut self, waker: Waker) {
        self.cache = Some(ImageCache::new(waker));
    }

    fn refilter(&mut self, tx: &mut Tx) {
        let query = self.filter.text.to_lowercase();
        self.shown.clear();
        for (index, album) in self.albums.iter().enumerate() {
            if query.is_empty() || album.search.contains(&query) {
                self.shown.push(index);
            }
        }
        self.shown_version = self.shown_version.wrapping_add(1);
        let visible_len = self.visible_albums.len();
        let count = visible_len.max(MIN_REFILTER_ALBUMS).min(self.shown.len());
        let range = 0..count;
        self.visible_albums = range.clone();
        self.load_covers(range);
        tx.scroll_to_y_f64(SCROLL_KEY, 0.0);
    }

    fn visible_rows_changed(&mut self, range: Range<usize>, columns: usize) -> bool {
        let start = range.start.min(self.shown.len());
        let end = range.end.min(self.shown.len()).max(start);
        let clamped = start..end;
        self.columns = columns.max(1);
        self.visible_albums = clamped.clone();
        self.load_covers(clamped)
    }

    fn layout_changed(&mut self, cover_pt: f32, columns: usize, scale: f32) -> bool {
        self.columns = columns.max(1);
        self.cover_pt = cover_pt;
        self.scale = scale;
        self.load_covers(self.clamped_visible_albums())
    }

    fn scroll_offset_changed(&mut self, max_y: f32) {
        self.scroll_max = max_y;
    }

    fn clamped_visible_albums(&self) -> Range<usize> {
        let start = self.visible_albums.start.min(self.shown.len());
        let end = self.visible_albums.end.min(self.shown.len()).max(start);
        start..end
    }

    fn load_covers(&mut self, visible: Range<usize>) -> bool {
        if self.cover_pt <= 0.0 || self.cover_images.is_empty() {
            return false;
        }
        let Some(cache) = self.cache.as_ref() else {
            return false;
        };
        let shown_len = self.shown.len();
        let start = visible.start.min(shown_len);
        let end = visible.end.min(shown_len).max(start);
        let margin = COVER_MARGIN_ROWS.saturating_mul(self.columns.max(1));
        let (wanted_start, wanted_end) = if start < end {
            (
                start.saturating_sub(margin),
                end.saturating_add(margin).min(shown_len),
            )
        } else {
            (0, 0)
        };
        let cover_count = self.cover_images.len();
        let mut wanted = Vec::with_capacity(wanted_end.saturating_sub(wanted_start));
        let mut seen = HashSet::new();
        for &album in &self.shown[wanted_start..wanted_end] {
            let cover = album % cover_count;
            if seen.insert(cover) {
                wanted.push(cover);
            }
        }
        let mut visible_covers = HashSet::new();
        for &album in &self.shown[start..end] {
            visible_covers.insert(album % cover_count);
        }
        let bank = &self.cover_images;
        self.retained.load(
            self.cover_pt,
            self.scale,
            &wanted,
            &visible_covers,
            cache,
            bank,
        )
    }
}

fn build_app(
    album_count: usize,
    seconds: Option<f64>,
    points_per_second: Option<f64>,
) -> App<Grid> {
    let (sender, frames) = mpsc::channel();
    let bench = Bench::new(seconds, points_per_second, frames);
    let covers = cover_bank();
    let mut spec = AppSpec::without_init(APP_TITLE, INITIAL_SIZE, view);
    spec.setup = Some(attach_waker);
    spec.poll = Some(poll);
    let app = App::new(spec).init(move || Grid::new(album_count, covers, bench));
    if seconds.is_none() {
        return app;
    }
    app.on_frame_presented(move |frame| {
        let sample = FrameSample {
            presented_at: frame.presented_at(),
            reported_at: Instant::now(),
        };
        if sender.send(sample).is_err() {
            tracing::debug!("the benchmark ended before the last frame was presented");
        }
    })
}

fn attach_waker(grid: &mut Grid, waker: Waker) {
    grid.attach_waker(waker);
}

fn poll(grid: &mut Grid, _clock: f64, tx: &mut Tx) -> bool {
    let pruned = grid.retained.prune_retiring();
    let scroll_max = grid.scroll_max;
    grid.bench.poll(scroll_max, tx);
    pruned
}

fn positive_env(name: &str) -> Option<f64> {
    let value = std::env::var(name).ok()?.trim().parse::<f64>().ok()?;
    (value.is_finite() && value > 0.0).then_some(value)
}

fn main() {
    ImageCache::set_gpu_budget(Some(GpuBudget {
        resident: GPU_RESIDENT_BUDGET_BYTES,
        volatile: GPU_VOLATILE_BUDGET_BYTES,
    }));
    build_app(
        ALBUM_COUNT,
        positive_env(BENCH_ENV),
        positive_env(BENCH_SPEED_ENV),
    )
    .run();
}
