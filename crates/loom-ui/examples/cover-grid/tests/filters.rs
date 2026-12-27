use rune::Ime;

use super::*;
use crate::covers::COVER_COUNT;

const EXPECTED_NANDU_MATCHES: usize = 1_250;

#[test]
fn clearing_a_zero_match_filter_shows_covers_again() {
    let mut rt = open(SMALL_ALBUM_COUNT);
    focus_filter(&mut rt);
    type_text(&mut rt, "zzzz");
    assert_eq!(rt.state.filter.text, "zzzz");
    assert_eq!(rt.state.shown.len(), 0);
    assert!(rt.presented(&album_key(0)).is_none());
    press_backspace(&mut rt, "zzzz".len());
    assert_eq!(rt.state.filter.text, "");
    assert_eq!(rt.state.shown.len(), SMALL_ALBUM_COUNT);
    rt.frame(TEST_FRAME_DT);
    assert!(
        rt.presented(&album_key(0)).is_some(),
        "tiles return after clearing the filter"
    );
    assert!(
        rt.state.retained.retained_contains(0),
        "covers return after clearing the filter"
    );
}

#[test]
fn refilter_recovers_covers_after_zero_matches_before_layout() {
    let mut rt = open(SMALL_ALBUM_COUNT);
    rt.update(|grid, tx| {
        grid.filter.text = "zzzz".to_owned();
        grid.refilter(tx);
    });
    assert_eq!(rt.state.shown.len(), 0);
    assert_eq!(rt.state.clamped_visible_albums().len(), 0);
    rt.update(|grid, tx| {
        grid.filter.text.clear();
        grid.refilter(tx);
    });
    assert_eq!(rt.state.shown.len(), SMALL_ALBUM_COUNT);
    let expected = MIN_REFILTER_ALBUMS.min(SMALL_ALBUM_COUNT);
    let range = rt.state.clamped_visible_albums();
    assert_eq!((range.start, range.end), (0, expected));
    let margin = COVER_MARGIN_ROWS.saturating_mul(rt.state.columns);
    let wanted_end = expected.saturating_add(margin).min(SMALL_ALBUM_COUNT);
    for cover in 0..wanted_end {
        assert!(
            rt.state.retained.retained_contains(cover),
            "refilter loaded cover {cover} before visible rows changed"
        );
    }
}

#[test]
fn refilter_loads_covers_when_old_visible_range_is_past_new_results() {
    let mut rt = open(REFILTER_ALBUM_COUNT);
    let away = f64::from(SCROLL_AWAY_ROWS) * row_pitch();
    rt.update(|_, tx| tx.scroll_to_y_f64(SCROLL_KEY, away));
    rt.frame(TEST_FRAME_DT);
    rt.frame(TEST_FRAME_DT);
    let before = rt.state.clamped_visible_albums();
    assert!(
        before.start > 1,
        "the grid is scrolled past the first results: {before:?}"
    );
    let query_album = REFILTER_ALBUM_COUNT - 1;
    let query = rt.state.albums[query_album].title.clone();
    rt.update(|grid, tx| {
        grid.filter.text.clone_from(&query);
        grid.refilter(tx);
    });
    assert_eq!(rt.state.shown, vec![query_album]);
    let range = rt.state.clamped_visible_albums();
    assert_eq!((range.start, range.end), (0, 1));
    let cover = query_album % COVER_COUNT;
    assert!(
        rt.state.retained.retained_contains(cover),
        "refilter loaded the new match's cover before layout"
    );
    rt.frame(TEST_FRAME_DT);
    assert!(rt.presented(&album_key(query_album)).is_some());
}

#[test]
fn filter_matches_exact_count_and_renders_only_matching_tiles() {
    let mut rt = open(ALBUM_COUNT);
    focus_filter(&mut rt);
    type_text(&mut rt, "Ñandú");
    assert_eq!(rt.state.filter.text, "Ñandú");
    assert_eq!(rt.state.shown.len(), EXPECTED_NANDU_MATCHES);
    assert_filtered_matches(&rt, "ñandú");
    assert!(
        rt.presented(&album_key(2)).is_some(),
        "the first matching tile is rendered"
    );
    assert!(
        rt.presented(&album_key(0)).is_none(),
        "a non-matching tile is not rendered"
    );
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
    assert_eq!(rt.state.filter.text, "");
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
    assert_eq!(
        rt.state.filter.text, "",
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
    assert_eq!(rt.state.filter.text, "");
    assert_eq!(rt.state.shown.len(), all);
    rt.ime(Ime::Commit("á".to_owned()));
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.filter.text, "á");
    assert_filtered_matches(&rt, "á");
    press_backspace(&mut rt, 1);
    assert_eq!(rt.state.filter.text, "");
    let kana = "にほん";
    rt.ime(Ime::Preedit(
        kana.to_owned(),
        Some((0, kana.len())),
        Vec::new(),
    ));
    rt.frame(TEST_FRAME_DT);
    assert_eq!(rt.state.filter.text, "");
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
    let before = scroll_offset(&rt);
    assert!(
        (before - SCROLL_TEST_OFFSET).abs() < SCROLL_EPSILON,
        "the grid scrolled before filtering: {before}"
    );
    focus_filter(&mut rt);
    type_text(&mut rt, "Álbum");
    let after = scroll_offset(&rt);
    assert!(
        after.abs() < SCROLL_EPSILON,
        "the filter reset the scroll to {after}"
    );
}
