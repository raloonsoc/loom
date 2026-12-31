use loom_domain::ContrastPreference;
use rune::{Key, Mods};

use loom_domain::{LibraryItems, RankedResults, SearchQuery};

use super::super::Results;
use super::super::best_result::{COVER_SIZE, HINT_ID};
use super::super::entries::{Entry, Found};
use super::super::rows::{ARTIST_ROW_PREFIX, SONG_ROW_PREFIX, TOP_RESULT_ID};
use super::super::view::{PALETTE_ID, SCRIM_ID};
use super::{EXACT_TITLE, Opened, open, press, search, search_for, selected_entry};
use crate::fixtures::FakeLibrary;
use crate::shell::test_support::{border_color, require_fixture, settle};

const SMALL_WIDTH: f32 = 480.0;
const SMALL_HEIGHT: f32 = 400.0;
const IDLE_HEIGHT_SHARE: f32 = 0.6;
const FOOTER_KEY: &str = "palette-footer";
const ACTIONS_KEY: &str = "palette-actions";
const MANY_ARTISTS: usize = 4;

fn rect(opened: &Opened, key: &str) -> [f32; 4] {
    require_fixture(opened.0.presented(key)).0
}

fn show_artists(opened: &mut Opened) {
    search(opened);
    let items = LibraryItems {
        artists: (0..MANY_ARTISTS)
            .map(|index| require_fixture(FakeLibrary::artist_named(index).ok()))
            .collect(),
        ..require_fixture(FakeLibrary::search_results().ok())
    };
    let query = require_fixture(SearchQuery::try_from("artist").ok());
    opened.0.update(move |shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.palette.results = Results::Ready {
                found: Found {
                    ranked: RankedResults::new(items, &query),
                    lyrics: Vec::new(),
                },
                query,
            };
        }
    });
    settle(&mut opened.0);
}

#[test]
fn the_best_result_is_large_and_says_what_return_does() {
    let mut opened = open();
    search_for(&mut opened, EXACT_TITLE);
    settle(&mut opened.0);

    let best = rect(&opened, TOP_RESULT_ID);
    let song = rect(&opened, &format!("{SONG_ROW_PREFIX}-1"));
    let hint = rect(&opened, HINT_ID);

    assert!(best[3] > COVER_SIZE && best[3] > song[3]);
    assert!(best[1] < song[1]);
    assert!(hint[0] > best[0] && hint[0] + hint[2] < best[0] + best[2]);

    press(&mut opened.0, Key::Down, Mods::NONE);
    settle(&mut opened.0);
    assert!(opened.0.presented(HINT_ID).is_none());
}

#[test]
fn the_artists_found_sit_side_by_side_and_the_arrows_walk_them_in_order() {
    let mut opened = open();
    show_artists(&mut opened);
    let shown: Vec<_> = (0..MANY_ARTISTS)
        .filter_map(|index| {
            let (rect, _) = opened
                .0
                .presented(&format!("{ARTIST_ROW_PREFIX}-{index}"))?;
            Some((index, rect))
        })
        .collect();

    assert!(shown.len() > 1, "{shown:?}");
    assert!(
        shown.windows(2).all(|pair| pair[0].1[0] < pair[1].1[0]
            && (pair[0].1[1] - pair[1].1[1]).abs() < f32::EPSILON),
        "{shown:?}"
    );

    let artists: Vec<_> = std::iter::from_fn(|| {
        let before = selected_entry(&opened.0);
        press(&mut opened.0, Key::Down, Mods::NONE);
        selected_entry(&opened.0).filter(|entry| Some(*entry) != before)
    })
    .filter(|entry| matches!(entry, Entry::Artist(_)))
    .collect();
    let expected: Vec<_> = shown
        .iter()
        .map(|(index, _)| Entry::Artist(*index))
        .collect();
    assert_eq!(artists, expected);
}

#[test]
fn the_page_darkens_under_the_whole_window_while_searching() {
    let mut opened = open();
    assert!(opened.0.presented(SCRIM_ID).is_none());
    search(&mut opened);
    settle(&mut opened.0);

    let window = rect(&opened, crate::shell::SHELL_KEY);

    assert_eq!(rect(&opened, SCRIM_ID), window);
}

#[test]
fn the_palette_fits_a_small_window_and_hugs_its_content() {
    let mut opened = open();
    opened.0.set_viewport((SMALL_WIDTH, SMALL_HEIGHT), 1.0);
    opened.0.frame(0.0);
    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    let ([x, y, w, h], _) = require_fixture(opened.0.presented(PALETTE_ID));

    assert!(x > 0.0, "palette left edge inside the viewport");
    assert!(
        x + w < SMALL_WIDTH,
        "palette right edge inside the viewport"
    );
    assert!(y + h < SMALL_HEIGHT, "palette bottom inside the viewport");
    assert!(
        h < SMALL_HEIGHT * IDLE_HEIGHT_SHARE,
        "the palette hugs its content"
    );
}

#[test]
fn the_palette_keeps_the_footer_on_screen_with_results_in_a_short_window() {
    let mut opened = open();
    opened.0.set_viewport((SMALL_WIDTH, SMALL_HEIGHT), 1.0);
    opened.0.frame(0.0);
    search(&mut opened);

    let ([_, _, _, panel_height], _) = require_fixture(opened.0.presented(PALETTE_ID));
    let ([_, footer_y, _, footer_height], _) = require_fixture(opened.0.presented(FOOTER_KEY));
    let ([_, actions_y, _, actions_height], _) = require_fixture(opened.0.presented(ACTIONS_KEY));
    assert!(
        footer_y + footer_height <= SMALL_HEIGHT,
        "the footer stays on screen: {footer_y} + {footer_height} in {SMALL_HEIGHT}"
    );
    assert!(
        actions_y + actions_height <= footer_y,
        "the actions sit above the footer"
    );
    assert!(
        panel_height <= SMALL_HEIGHT,
        "the panel cannot grow past the window"
    );
}

#[test]
fn the_selected_result_has_a_border_only_with_increased_contrast() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let mut opened = open();
        opened
            .0
            .update(move |shell, _| shell.settings.contrast = contrast);
        search_for(&mut opened, EXACT_TITLE);
        settle(&mut opened.0);

        assert_eq!(
            border_color(&opened.0, TOP_RESULT_ID).is_some(),
            contrast == ContrastPreference::Increased
        );
    }
}
