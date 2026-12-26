use std::collections::HashSet;
use std::sync::Arc;

use rune::{Image, ImageCache};

use super::*;
use crate::covers::{
    COVER_COUNT, COVER_SIZE, PNG_DIMENSION_BYTES, PNG_HEIGHT_OFFSET, PNG_SIGNATURE,
    PNG_WIDTH_OFFSET,
};
use crate::layout::{cover_size, grid_layout};

const FNV_OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;
const FNV_WORD_BYTES: usize = 8;

fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    Some((
        read_u32_be(bytes, PNG_WIDTH_OFFSET)?,
        read_u32_be(bytes, PNG_HEIGHT_OFFSET)?,
    ))
}

fn read_u32_be(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + PNG_DIMENSION_BYTES)?;
    let array: [u8; PNG_DIMENSION_BYTES] = slice.try_into().ok()?;
    Some(u32::from_be_bytes(array))
}

fn fingerprint(bytes: &[u8]) -> u64 {
    let mut hash = FNV_OFFSET;
    let (chunks, remainder) = bytes.as_chunks::<FNV_WORD_BYTES>();
    for chunk in chunks {
        hash ^= u64::from_le_bytes(*chunk);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    for &byte in remainder {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

#[test]
fn retained_covers_decode() {
    let rt = open(SMALL_ALBUM_COUNT);
    let covers = rt.state.retained.retained_covers();
    assert!(!covers.is_empty(), "covers were requested");
    for cover in covers {
        let size = decode_cover(&rt, cover);
        assert!(
            size.is_some_and(decoded_size),
            "retained cover {cover} decoded to {size:?}"
        );
        assert!(
            rt.state
                .retained
                .image(cover)
                .is_some_and(|image| image.size().is_some()),
            "cover {cover} has decoded pixels"
        );
    }
}

#[test]
fn cover_lru_is_keyed_by_cover_index() {
    let mut rt = open(COVER_COUNT + 1);
    let initial: HashSet<usize> = rt.state.retained.retained_covers().into_iter().collect();
    assert!(initial.contains(&0));
    assert!(initial.contains(&1));
    assert!(decode_cover(&rt, 0).is_some_and(decoded_size));
    assert!(decode_cover(&rt, 1).is_some_and(decoded_size));
    let Some(id0) = rt.state.retained.image(0).map(Image::id) else {
        assert!(rt.state.retained.image(0).is_none(), "cover 0 is retained");
        return;
    };
    let Some(id1) = rt.state.retained.image(1).map(Image::id) else {
        assert!(rt.state.retained.image(1).is_none(), "cover 1 is retained");
        return;
    };
    assert_ne!(id0, id1, "different covers have different image ids");
    let max_y = scroll_max(&rt);
    assert!(max_y > 0.0, "the grid scrolls");
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, max_y));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    let last_album = COVER_COUNT;
    assert!(
        rt.presented(&album_key(last_album)).is_some(),
        "album N + COVER_COUNT is presented"
    );
    assert!(
        rt.state.retained.retained_contains(0),
        "album N and N + COVER_COUNT share cover 0"
    );
    assert_eq!(rt.state.retained.image(0).map(Image::id), Some(id0));
    let visible = rt.state.clamped_visible_albums();
    let margin = COVER_MARGIN_ROWS.saturating_mul(rt.state.columns);
    let count = rt.state.cover_images.len();
    let mut expected = initial;
    let start = visible.start.saturating_sub(margin);
    let end = visible.end.saturating_add(margin).min(rt.state.shown.len());
    for &album in &rt.state.shown[start..end] {
        expected.insert(album % count);
    }
    assert_eq!(
        rt.state.retained.fetches(),
        expected.len(),
        "album N + COVER_COUNT reused cover 0 instead of fetching it again"
    );
}

#[test]
fn retarget_keeps_the_old_cover_as_fallback_until_replaced() {
    let mut rt = open(SMALL_ALBUM_COUNT);
    assert!(decode_cover(&rt, 0).is_some_and(decoded_size));
    let Some(old_id) = rt.state.retained.image(0).map(Image::id) else {
        assert!(rt.state.retained.image(0).is_none(), "cover 0 is retained");
        return;
    };
    let (_, card_width) = grid_layout(TEST_WINDOW_SIZE.0);
    let cover_pt = cover_size(card_width);
    let columns = rt.state.columns;
    rt.update(|grid, _| {
        grid.layout_changed(cover_pt, columns, SCALE_CHANGE);
    });
    assert_eq!(
        rt.state.retained.fallback_image(0).map(Image::id),
        Some(old_id),
        "the old cover stays drawable while the new size decodes"
    );
    assert_ne!(
        rt.state.retained.image(0).map(Image::id),
        Some(old_id),
        "a new image is requested for the new device pixel target"
    );
}

#[test]
fn generated_png_covers_decode_in_image_cache() {
    let bank = cover_bank();
    assert_eq!(bank.len(), COVER_COUNT);
    let first = bank[0].clone();
    assert!(first.starts_with(PNG_SIGNATURE));
    let cache = ImageCache::new(Arc::new(|| {}));
    let (_, card_width) = grid_layout(TEST_WINDOW_SIZE.0);
    let cover_pt = cover_size(card_width);
    let full = cache.load(first.clone());
    assert_eq!(full.wait(), Ok([COVER_SIZE, COVER_SIZE]));
    let scaled = cache.load_scaled(first, cover_pt, TEST_SCALE);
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
