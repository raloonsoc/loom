use std::collections::HashSet;
use std::sync::Arc;

use rune::{Env, ImageCache, Ime, Key, KeyEvent, Mods, Runtime};

use super::*;
use crate::covers::{COVER_COUNT, COVER_SIZE, PNG_SIGNATURE};

const TEST_SCALE: f32 = 2.0;
const TEST_FRAME_DT: f64 = 1.0 / 60.0;
const INITIAL_FRAMES: usize = 4;
const BUILT_TILE_LIMIT: usize = 200;
const WHEEL_NOTCH: f32 = 50_000.0;
const WHEEL_STEP_LIMIT: usize = 64;
const SCROLL_EPSILON: f64 = 1.0;
const SCROLL_TEST_OFFSET: f64 = 5_000.0;
const SCROLL_BOUND_STEPS: u32 = 150;
const TEST_COVER_PT: f32 = 164.0;
const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn open(album_count: usize) -> Runtime<Grid> {
    let mut rt = build_app(album_count, None, None).headless_runtime(
        INITIAL_SIZE,
        Env {
            system_dark: true,
            scale: TEST_SCALE,
        },
    );
    for _ in 0..INITIAL_FRAMES {
        rt.frame(TEST_FRAME_DT);
    }
    rt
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

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    let width = u32::from_be_bytes(bytes.get(16..20)?.try_into().ok()?);
    let height = u32::from_be_bytes(bytes.get(20..24)?.try_into().ok()?);
    Some((width, height))
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[test]
fn first_frame_builds_only_the_visible_tiles() {
    let mut rt = open(ALBUM_COUNT);
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.shown.len(), ALBUM_COUNT);
    let first = album_key(0);
    assert!(
        rt.presented(&first).is_some(),
        "the first tile is presented"
    );
    let far = album_key(ALBUM_COUNT / 2);
    assert!(rt.presented(&far).is_none(), "a far tile is not built");
    let built = built_tile_count(&rt);
    assert!(built > 0, "the visible tiles are built");
    assert!(
        built < BUILT_TILE_LIMIT,
        "built {built} tiles of {ALBUM_COUNT}"
    );
    assert!(
        rt.state.retained.contains_key(&0),
        "the first visible tile requested its cover"
    );
    assert!(rt.state.retained.len() <= COVER_RETAIN_LIMIT);
}

#[test]
fn wheel_to_the_end_presents_the_last_album() {
    let mut rt = open(ALBUM_COUNT);
    rt.set_wheel_glide(false);
    let initial_max = rt
        .scroll_max_f64(SCROLL_KEY)
        .map_or(0.0, |(_, value)| value);
    assert!(initial_max > 1_000.0, "the grid scrolls: {initial_max}");
    assert!(
        rt.find(SCROLL_KEY).is_some(),
        "the scroll viewport is drawn"
    );
    let Some((x, y)) = rt.find(SCROLL_KEY) else {
        return;
    };
    let mut reached = false;
    for _ in 0..WHEEL_STEP_LIMIT {
        let max_y = rt
            .scroll_max_f64(SCROLL_KEY)
            .map_or(0.0, |(_, value)| value);
        let offset = rt
            .scroll_offset_f64(SCROLL_KEY)
            .map_or(0.0, |(_, value)| value);
        if offset >= max_y - SCROLL_EPSILON {
            reached = true;
            break;
        }
        rt.wheel(x, y, -WHEEL_NOTCH);
        rt.frame(TEST_FRAME_DT);
    }
    assert!(reached, "the wheel reaches the end of the grid");
    rt.frame(TEST_FRAME_DT);
    let last = album_key(ALBUM_COUNT - 1);
    assert!(rt.presented(&last).is_some(), "the last album is presented");
}

#[test]
fn accented_typing_filters_by_title_or_artist_case_insensitively() {
    let mut rt = open(ALBUM_COUNT);
    focus_filter(&mut rt);
    let field = rt
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(FILTER_KEY));
    assert!(field.is_some(), "the filter field exists");
    if let Some(field) = field {
        assert_eq!(field.label.as_deref(), Some(FILTER_LABEL));
        assert_eq!(field.role, "textbox");
    }
    type_text(&mut rt, "ÁLBUM");
    assert_eq!(rt.state.filter.text, "ÁLBUM");
    let upper_hits = rt.state.shown.len();
    assert_filtered_matches(&rt, "álbum");
    press_backspace(&mut rt, "ÁLBUM".chars().count());
    assert!(rt.state.filter.text.is_empty());
    assert_eq!(rt.state.shown.len(), ALBUM_COUNT);
    type_text(&mut rt, "álbum");
    assert_eq!(
        rt.state.shown.len(),
        upper_hits,
        "upper and lower accented letters match alike"
    );
    press_backspace(&mut rt, "álbum".chars().count());
    type_text(&mut rt, "ÉLENA");
    assert_filtered_matches(&rt, "élena");
    press_backspace(&mut rt, "ÉLENA".chars().count());
    type_text(&mut rt, "canción");
    assert_filtered_matches(&rt, "canción");
}

#[test]
fn ime_preedit_is_ignored_until_commit_filters() {
    let mut rt = open(ALBUM_COUNT);
    focus_filter(&mut rt);
    let all = rt.state.shown.len();
    let acute = "´";
    rt.ime(Ime::Preedit(
        acute.to_owned(),
        Some((0, acute.len())),
        Vec::new(),
    ));
    rt.frame(TEST_FRAME_DT);
    assert!(
        rt.state.filter.text.is_empty(),
        "preedit stays out of the field text"
    );
    assert_eq!(
        rt.state.shown.len(),
        all,
        "the filter ignores uncommitted preedit"
    );
    let composed = "´a";
    rt.ime(Ime::Preedit(
        composed.to_owned(),
        Some((0, composed.len())),
        Vec::new(),
    ));
    rt.frame(TEST_FRAME_DT);
    assert!(rt.state.filter.text.is_empty());
    assert_eq!(rt.state.shown.len(), all);
    rt.ime(Ime::Commit("á".to_owned()));
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.filter.text, "á");
    assert_filtered_matches(&rt, "á");
    press_backspace(&mut rt, 1);
    assert!(rt.state.filter.text.is_empty());
    let kana = "にほん";
    rt.ime(Ime::Preedit(
        kana.to_owned(),
        Some((0, kana.len())),
        Vec::new(),
    ));
    rt.frame(TEST_FRAME_DT);
    assert!(rt.state.filter.text.is_empty());
    assert_eq!(rt.state.shown.len(), all);
    rt.ime(Ime::Commit("日本".to_owned()));
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.filter.text, "日本");
    assert_filtered_matches(&rt, "日本");
}

#[test]
fn changing_the_filter_resets_the_scroll() {
    let mut rt = open(ALBUM_COUNT);
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, SCROLL_TEST_OFFSET));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    let before = rt
        .scroll_offset_f64(SCROLL_KEY)
        .map_or(0.0, |(_, value)| value);
    assert!(
        (before - SCROLL_TEST_OFFSET).abs() < SCROLL_EPSILON,
        "the grid scrolled before filtering: {before}"
    );
    focus_filter(&mut rt);
    type_text(&mut rt, "Álbum");
    let after = rt
        .scroll_offset_f64(SCROLL_KEY)
        .map_or(f64::NAN, |(_, value)| value);
    assert!(
        after.abs() < SCROLL_EPSILON,
        "the filter reset the scroll to {after}"
    );
}

#[test]
fn generated_png_covers_decode_in_image_cache() {
    let bank = cover_bank();
    assert_eq!(bank.len(), COVER_COUNT);
    let first = bank[0].clone();
    assert!(first.starts_with(PNG_SIGNATURE));
    let cache = ImageCache::new(Arc::new(|| {}));
    let full = cache.load(first.clone());
    assert_eq!(full.wait(), Ok([COVER_SIZE, COVER_SIZE]));
    let scaled = cache.load_scaled(first, TEST_COVER_PT, TEST_SCALE);
    assert!(scaled.wait().is_ok(), "the scaled cover decodes");
    assert!(
        scaled.size().is_some(),
        "the scaled cover has decoded pixels"
    );
    let other = cache.load(bank[1].clone());
    assert_ne!(full.id(), other.id(), "distinct covers have distinct ids");
}

#[test]
fn generated_covers_are_distinct_400x400_pngs() {
    let bank = cover_bank();
    assert_eq!(bank.len(), COVER_COUNT);
    let mut seen = HashSet::new();
    for cover in bank.iter() {
        assert!(cover.starts_with(PNG_SIGNATURE));
        assert_eq!(png_dimensions(cover), Some((COVER_SIZE, COVER_SIZE)));
        assert!(seen.insert(fingerprint(cover)), "a cover repeated");
    }
}

#[test]
fn scrolling_the_whole_grid_keeps_retained_covers_bounded() {
    let mut rt = open(ALBUM_COUNT);
    let max_y = rt
        .scroll_max_f64(SCROLL_KEY)
        .map_or(0.0, |(_, value)| value);
    assert!(max_y > 1_000.0, "the grid scrolls: {max_y}");
    let mut peak = 0_usize;
    for step in 0..=SCROLL_BOUND_STEPS {
        let fraction = f64::from(step) / f64::from(SCROLL_BOUND_STEPS);
        let target = max_y * fraction;
        rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, target));
        rt.frame(TEST_FRAME_DT);
        rt.frame(TEST_FRAME_DT);
        let retained = rt.state.retained.len();
        peak = peak.max(retained);
        assert!(
            retained <= COVER_RETAIN_LIMIT,
            "retained {retained} covers at step {step}"
        );
        assert!(retained <= rt.state.shown.len());
    }
    assert!(peak > 0, "covers loaded while scrolling");
    let last_index = ALBUM_COUNT - 1;
    assert!(
        rt.state.retained.contains_key(&last_index),
        "the last album loaded its cover"
    );
    let last = album_key(last_index);
    assert!(rt.presented(&last).is_some(), "the last album is presented");
}
