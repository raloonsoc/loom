use rune::Image;

use super::*;
use crate::covers::COVER_COUNT;
use crate::layout::{cover_size, grid_layout};
use crate::store::decode_target_px;

#[test]
fn first_frame_builds_only_the_visible_tiles() {
    let mut rt = open(ALBUM_COUNT);
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.shown.len(), ALBUM_COUNT);
    assert!(
        rt.presented(&album_key(0)).is_some(),
        "the first tile is presented"
    );
    assert!(
        rt.presented(&album_key(ALBUM_COUNT / 2)).is_none(),
        "a far tile is not built"
    );
    let built = built_tile_count(&rt);
    assert!(built > 0, "the visible tiles are built");
    assert!(
        built < BUILT_TILE_LIMIT,
        "built {built} tiles of {ALBUM_COUNT}"
    );
    assert!(
        rt.state.retained.retained_contains(0),
        "the first visible tile requested its cover"
    );
    assert_eq!(rt.state.retained.retained_capacity(), COVER_RETAIN_LIMIT);
    assert!(rt.state.retained.retained_len() <= COVER_RETAIN_LIMIT);
}

#[test]
fn wheel_to_the_end_presents_the_last_album() {
    let mut rt = open(ALBUM_COUNT);
    rt.set_wheel_glide(false);
    let initial_max = scroll_max(&rt);
    assert!(initial_max > 1_000.0, "the grid scrolls: {initial_max}");
    let Some((x, y)) = rt.find(SCROLL_KEY) else {
        assert!(
            rt.find(SCROLL_KEY).is_none(),
            "the scroll viewport is drawn"
        );
        return;
    };
    let mut reached = false;
    for _ in 0..WHEEL_STEP_LIMIT {
        let max_y = scroll_max(&rt);
        let offset = scroll_offset(&rt);
        if offset >= max_y - SCROLL_EPSILON {
            reached = true;
            break;
        }
        rt.wheel(x, y, -WHEEL_NOTCH);
        rt.frame(TEST_FRAME_DT);
    }
    assert!(reached, "the wheel reaches the end of the grid");
    rt.frame(TEST_FRAME_DT);
    assert!(
        rt.presented(&album_key(ALBUM_COUNT - 1)).is_some(),
        "the last album is presented"
    );
}

#[test]
fn scrolling_away_and_back_does_not_re_decode_retained_covers() {
    let mut rt = open(40);
    assert!(decode_cover(&rt, 0).is_some_and(decoded_size));
    let Some(id_before) = rt.state.retained.image(0).map(Image::id) else {
        assert!(rt.state.retained.image(0).is_none(), "cover 0 is retained");
        return;
    };
    let away = f64::from(SCROLL_AWAY_ROWS) * row_pitch();
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, away));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    assert!(
        rt.state.retained.retained_contains(0),
        "cover 0 stays in the LRU while scrolled away"
    );
    let fetches_away = rt.state.retained.fetches();
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, 0.0));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.retained.image(0).map(Image::id), Some(id_before));
    assert!(
        rt.state
            .retained
            .image(0)
            .is_some_and(|image| image.size().is_some()),
        "cover 0 is still decoded after scrolling back"
    );
    assert_eq!(
        rt.state.retained.fetches(),
        fetches_away,
        "scrolling back did not request the covers again"
    );
}

#[test]
fn scrolling_far_keeps_retained_covers_bounded_and_protects_visible() {
    let mut rt = open(ALBUM_COUNT);
    let limit = COVER_RETAIN_LIMIT;
    assert_eq!(rt.state.retained.retained_capacity(), limit);
    let pitch = row_pitch();
    let mut peak = 0_usize;
    for step in 0..=SCROLL_BOUND_STEPS {
        let row = step * COVER_BOUND_STRIDE;
        let target = f64::from(row) * pitch;
        rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, target));
        rt.frame(TEST_FRAME_DT);
        rt.frame(TEST_FRAME_DT);
        let retained = rt.state.retained.retained_len();
        peak = peak.max(retained);
        assert!(
            retained <= limit,
            "retained {retained} covers at step {step}"
        );
        assert!(retained <= rt.state.retained.retained_capacity());
        for cover in visible_cover_indices(&rt) {
            assert!(
                rt.state.retained.retained_contains(cover),
                "visible cover {cover} was evicted at step {step}"
            );
        }
    }
    assert_eq!(peak, limit, "the LRU reaches its bound");
    let max_y = scroll_max(&rt);
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, max_y));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    let last_album = ALBUM_COUNT - 1;
    assert!(
        rt.state
            .retained
            .retained_contains(last_album % COVER_COUNT)
    );
    assert!(rt.presented(&album_key(last_album)).is_some());
    assert!(rt.state.retained.retained_len() <= limit);
}

#[test]
fn window_resize_matches_grid_layout_columns_and_width() {
    let mut rt = open(REFILTER_ALBUM_COUNT);
    rt.set_viewport(RESIZE_WINDOW_SIZE, TEST_SCALE);
    for _ in 0..INITIAL_FRAMES {
        rt.frame(TEST_FRAME_DT);
    }
    let (columns, card_width) = grid_layout(RESIZE_WINDOW_SIZE.0);
    assert_eq!(rt.state.columns, columns);
    for cover in visible_cover_indices(&rt) {
        assert!(
            rt.state.retained.retained_contains(cover),
            "visible cover {cover} was requested after the resize"
        );
    }
    let first = element_rect(&rt, &album_key(0));
    let second = element_rect(&rt, &album_key(1));
    let next_row = element_rect(&rt, &album_key(columns));
    assert!(
        first.is_some() && second.is_some() && next_row.is_some(),
        "the first row and second row are drawn"
    );
    if let (Some(first), Some(second), Some(next_row)) = (first, second, next_row) {
        assert!(
            (first[2] - card_width).abs() < RECT_EPSILON,
            "tile width {} differs from grid_layout width {card_width}",
            first[2]
        );
        let column_gap = second[0] - (first[0] + first[2]);
        assert!(
            (column_gap - COLUMN_GAP).abs() < RECT_EPSILON,
            "column gap {column_gap} differs from {COLUMN_GAP}"
        );
        let row_gap = next_row[1] - (first[1] + first[3]);
        assert!(
            (row_gap - ROW_GAP).abs() < RECT_EPSILON,
            "row gap {row_gap} differs from {ROW_GAP}"
        );
        assert!(
            (next_row[0] - first[0]).abs() < RECT_EPSILON,
            "the second row starts in the first column"
        );
    }
}

#[test]
fn scale_change_refreshes_cover_decode_target_without_scroll_or_resize() {
    let mut rt = open(SMALL_ALBUM_COUNT);
    assert!(decode_cover(&rt, 0).is_some_and(decoded_size));
    let (_, card_width) = grid_layout(TEST_WINDOW_SIZE.0);
    let cover_pt = cover_size(card_width);
    let old_target = decode_target_px(cover_pt, TEST_SCALE);
    let Some(old_id) = rt.state.retained.image(0).map(Image::id) else {
        assert!(rt.state.retained.image(0).is_none(), "cover 0 is retained");
        return;
    };
    assert!(
        rt.state
            .retained
            .target_px(0)
            .is_some_and(|target| (target - old_target).abs() < RECT_EPSILON)
    );
    rt.set_viewport(TEST_WINDOW_SIZE, SCALE_CHANGE);
    for _ in 0..INITIAL_FRAMES {
        rt.frame(TEST_FRAME_DT);
    }
    let new_target = decode_target_px(cover_pt, SCALE_CHANGE);
    assert!(
        (old_target - new_target).abs() >= RECT_EPSILON,
        "the scale change moved the device pixel target from {old_target} to {new_target}"
    );
    assert!((rt.state.scale - SCALE_CHANGE).abs() < RECT_EPSILON);
    assert!(
        rt.state
            .retained
            .target_px(0)
            .is_some_and(|target| (target - new_target).abs() < RECT_EPSILON),
        "cover 0 retargeted to {new_target}"
    );
    assert_ne!(
        rt.state.retained.image(0).map(Image::id),
        Some(old_id),
        "the cover was fetched for the new device pixel size"
    );
}
