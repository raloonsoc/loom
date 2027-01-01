use std::time::Duration;

use rune::{ElementInfo, Runtime};

use super::super::cover::COVER_ID;
use super::super::header::{EMPTY_ID, TITLE_ID, songs_and_length};
use super::super::{MORE_ID, PLAY_ID, SHUFFLE_ID, TRACKS_LIST_ID};
use super::{LONG_PLAYLIST, drag_row, open_default, open_page, page_ids};
use crate::shell::Shell;
use crate::shell::playlist_shelf::entry_id;
use crate::shell::test_support::{pump, require_fixture, settle};
use crate::shell::title_bar::TITLE_BAR_KEY;

const COVER_SIDE: f32 = 220.0;
const COVER_GAP: f32 = 30.0;
const SCROLLED: f32 = -400.0;
const NEW_PLAYLIST: usize = 2;

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    require_fixture(runtime.presented(key)).0
}

fn text_of(runtime: &Runtime<Shell>, key: &str) -> Option<String> {
    runtime
        .elements()
        .into_iter()
        .find(|element: &ElementInfo| element.key.as_deref() == Some(key))
        .and_then(|element| element.text)
}

#[test]
fn the_whole_cover_goes_beside_the_name_and_the_buttons() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);

    let [left, top, width, height] = rect(&runtime, COVER_ID);
    assert_eq!([width, height], [COVER_SIDE, COVER_SIDE]);
    let beside = left + COVER_SIDE + COVER_GAP;
    for key in [TITLE_ID, PLAY_ID] {
        let [x, y, _, _] = rect(&runtime, key);
        assert!(
            (x - beside).abs() < 1.0,
            "{key} starts at {x}, not {beside}"
        );
        assert!(y >= top, "{key} is beside the cover");
    }
    let [play, shuffle, more] = [PLAY_ID, SHUFFLE_ID, MORE_ID].map(|key| rect(&runtime, key));
    assert!(play[0] < shuffle[0] && shuffle[0] < more[0]);
    assert!((play[1] + play[3] - top - COVER_SIDE).abs() <= 1.0);
    let first = rect(&runtime, &format!("{TRACKS_LIST_ID}-0"));
    assert!(first[1] >= top + COVER_SIDE);
}

#[test]
fn the_name_of_the_playlist_is_not_repeated_in_the_title_bar() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);

    let [_, _, _, bar] = rect(&runtime, TITLE_BAR_KEY);
    let above: Vec<_> = runtime
        .elements()
        .into_iter()
        .filter(|element| element.rect[1] < bar)
        .filter_map(|element| element.text)
        .filter(|text| text.starts_with("Playlist"))
        .collect();
    assert_eq!(above, Vec::<String>::new());
}

#[test]
fn the_header_scrolls_away_with_the_songs() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    let before = rect(&runtime, COVER_ID);

    runtime.wheel(600.0, 600.0, SCROLLED);
    runtime.frame(1.0 / 60.0);
    settle(&mut runtime);

    let after = runtime.presented(COVER_ID).map(|(rect, _)| rect[1]);
    assert!(
        after.is_none_or(|top| top < before[1]),
        "the cover moved up with the songs"
    );
}

#[test]
fn songs_can_be_moved_once_the_header_is_out_of_the_way() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    runtime.wheel(600.0, 600.0, SCROLLED);
    runtime.frame(1.0 / 60.0);
    settle(&mut runtime);
    let ids = require_fixture(page_ids(&runtime));

    drag_row(&mut runtime, 8, 6);

    let moved = require_fixture(page_ids(&runtime));
    assert_eq!(moved[6], ids[8]);
    assert_eq!(moved[7], ids[6]);
}

#[test]
fn an_empty_playlist_says_how_to_fill_it_and_has_nothing_to_play() {
    let (mut runtime, executor, _connector) = open_default();
    runtime.update(|shell, _| shell.create_playlist("Empty".to_owned()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    open_page(&mut runtime, &executor, NEW_PLAYLIST);
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_some());

    assert_eq!(
        text_of(&runtime, EMPTY_ID).as_deref(),
        Some("No songs yet. Add them from the menu of any song or album.")
    );
    assert!(runtime.find(PLAY_ID).is_none());
    assert!(runtime.find(SHUFFLE_ID).is_none());
    assert!(runtime.find(MORE_ID).is_some());
}

#[test]
fn the_length_of_a_long_playlist_is_read_in_hours() {
    let minutes = |minutes: u64| Duration::from_secs(minutes * 60);
    for (songs, length, expected) in [
        (0, minutes(0), "0 songs"),
        (1, minutes(3), "1 song · 3 min"),
        (2, Duration::from_secs(61), "2 songs · 2 min"),
        (20, minutes(60), "20 songs · 1 h"),
        (700, minutes(1917), "700 songs · 31 h 57 min"),
    ] {
        assert_eq!(songs_and_length(songs, length), expected);
    }
}
