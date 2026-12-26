mod bench;
mod covers;
mod filters;
mod grid;

use rune::{Env, Key, KeyEvent, Mods, Runtime};

use super::*;
use crate::covers::COVER_SIZE;
use crate::layout::{card_height, grid_layout};

const TEST_SCALE: f32 = 1.0;
const TEST_FRAME_DT: f64 = 1.0 / 60.0;
const TEST_WINDOW_SIZE: (f32, f32) = (560.0, 380.0);
const INITIAL_FRAMES: usize = 4;
const BUILT_TILE_LIMIT: usize = 200;
const WHEEL_NOTCH: f32 = 10_000_000.0;
const WHEEL_STEP_LIMIT: usize = 8;
const SCROLL_EPSILON: f64 = 1.0;
const SCROLL_TEST_OFFSET: f64 = 5_000.0;
const SCROLL_BOUND_STEPS: u32 = 30;
const COVER_BOUND_STRIDE: u32 = 7;
const SCROLL_AWAY_ROWS: u32 = 6;
const SMALL_ALBUM_COUNT: usize = 12;
const REFILTER_ALBUM_COUNT: usize = 30;
const RESIZE_WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
const SCALE_CHANGE: f32 = 2.0;
const RECT_EPSILON: f32 = 1.0;

fn open_with(album_count: usize, size: (f32, f32), scale: f32) -> Runtime<Grid> {
    let mut rt = build_app(album_count, None, None).headless_runtime(
        size,
        Env {
            system_dark: true,
            scale,
        },
    );
    for _ in 0..INITIAL_FRAMES {
        rt.frame(TEST_FRAME_DT);
    }
    rt
}

fn open(album_count: usize) -> Runtime<Grid> {
    open_with(album_count, TEST_WINDOW_SIZE, TEST_SCALE)
}

fn focus_filter(rt: &mut Runtime<Grid>) {
    assert!(
        rt.find(FILTER_KEY).is_some(),
        "the filter field is drawn and focusable"
    );
    let Some((x, y)) = rt.find(FILTER_KEY) else {
        return;
    };
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(TEST_FRAME_DT);
}

fn type_text(rt: &mut Runtime<Grid>, text: &str) {
    rt.key(KeyEvent {
        key: Key::Text(text.to_owned()),
        mods: Mods::default(),
    });
    rt.frame(TEST_FRAME_DT);
}

fn press_backspace(rt: &mut Runtime<Grid>, times: usize) {
    for _ in 0..times {
        rt.key(KeyEvent {
            key: Key::Backspace,
            mods: Mods::default(),
        });
        rt.frame(TEST_FRAME_DT);
    }
}

fn album_key(index: usize) -> String {
    format!("{ALBUM_KEY_PREFIX}{index}")
}

fn built_tile_count(rt: &Runtime<Grid>) -> usize {
    rt.elements()
        .iter()
        .filter(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with(ALBUM_KEY_PREFIX))
        })
        .count()
}

fn assert_filtered_matches(rt: &Runtime<Grid>, needle: &str) {
    assert!(
        !rt.state.shown.is_empty(),
        "the filter matches some albums for {needle:?}"
    );
    assert!(
        rt.state.shown.len() < ALBUM_COUNT,
        "the filter hides some albums for {needle:?}"
    );
    assert!(
        rt.state
            .shown
            .iter()
            .all(|&album| rt.state.albums[album].search.contains(needle)),
        "every shown album matches {needle:?}"
    );
}

fn decode_cover(rt: &Runtime<Grid>, cover: usize) -> Option<[u32; 2]> {
    rt.state.retained.image(cover)?.wait().ok()
}

fn decoded_size(size: [u32; 2]) -> bool {
    size[0] > 0 && size[1] > 0 && size[0] <= COVER_SIZE && size[1] <= COVER_SIZE
}

fn scroll_max(rt: &Runtime<Grid>) -> f64 {
    rt.scroll_max_f64(SCROLL_KEY)
        .map_or(0.0, |(_, value)| value)
}

fn scroll_offset(rt: &Runtime<Grid>) -> f64 {
    rt.scroll_offset_f64(SCROLL_KEY)
        .map_or(f64::NAN, |(_, value)| value)
}

fn row_pitch() -> f64 {
    let (_, card_width) = grid_layout(TEST_WINDOW_SIZE.0);
    f64::from(card_height(card_width) + ROW_GAP)
}

fn element_rect(rt: &Runtime<Grid>, key: &str) -> Option<[f32; 4]> {
    rt.elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map(|element| element.rect)
}

fn visible_cover_indices(rt: &Runtime<Grid>) -> Vec<usize> {
    let count = rt.state.cover_images.len();
    let range = rt.state.clamped_visible_albums();
    rt.state.shown[range]
        .iter()
        .map(|&album| album % count)
        .collect()
}
