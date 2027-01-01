use std::time::Duration;

use loom_domain::{
    AlbumId, CoverArtId, LibraryItems, LyricLine, Lyrics, LyricsOffset, SearchQuery, SyncedLyrics,
};
use rune::{Key, Mods, Runtime};

use super::super::footer::stats_label;
use super::super::rows::LYRICS_ROW_PREFIX;
use super::super::search::{PALETTE_COUNT_TASK, PALETTE_SEARCH_TASK, SEARCH_DEBOUNCE, Searched};
use super::super::view::PALETTE_INPUT_ID;
use super::{
    FINAL_QUERY, FIRST_ALBUM, open, open_with_connector, palette, press, search, search_for,
    shown_query, type_chars, type_text, typed,
};
use crate::CoverArea;
use crate::LyricsIndex;
use crate::ServerConnector;
use crate::fixtures::{FakeConnector, FakeLibrary, LIBRARY_TRACKS, saved_server};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{pump, require_fixture, reset_view_renders, settle, view_renders};
use crate::shell::{Page, Shell};

const SLOW_QUERY: &str = "lem";
const LATER_TYPING: &str = "onade";
const NEWER_QUERY: &str = "lemonade";
const OTHER_QUERY: &str = "blue";

fn footer_stats(runtime: &Runtime<Shell>) -> Option<String> {
    let palette = palette(runtime)?;
    stats_label(palette.track_count, palette.latency)
}

fn search_requests(connector: &FakeConnector) -> Vec<String> {
    connector
        .library
        .search_requests()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn typing_quickly_searches_only_for_the_final_query() {
    let mut opened = open();
    search(&mut opened);

    assert_eq!(search_requests(&opened.2), vec![FINAL_QUERY.to_owned()]);
    assert_eq!(shown_query(&opened.0), Some(FINAL_QUERY.to_owned()));
}

#[test]
fn a_captured_search_always_shows_the_same_time() {
    let mut opened = open();
    opened
        .0
        .update(|shell, _| shell.capture_palette_search(FINAL_QUERY));
    pump(&mut opened.0, &opened.1);

    let stats = require_fixture(footer_stats(&opened.0));
    assert!(stats.ends_with("12 ms"), "{stats}");
    assert_eq!(shown_query(&opened.0), Some(FINAL_QUERY.to_owned()));
}

#[test]
fn a_slow_response_for_an_older_query_does_not_replace_newer_results() {
    let mut opened = open();
    search_for(&mut opened, SLOW_QUERY);
    let slow_generation = require_fixture(palette(&opened.0).map(|palette| palette.generation));
    type_text(&mut opened.0, &opened.1, LATER_TYPING);
    let Some(owner) = opened.0.state.browser().map(|browser| browser.id) else {
        unreachable!("the library is open");
    };
    let Ok(slow) = SearchQuery::try_from(SLOW_QUERY) else {
        unreachable!("the slow query is valid");
    };

    opened.0.update(move |shell, _| {
        let _ = shell.finish_palette_search(
            owner,
            slow_generation,
            slow,
            Searched {
                result: Ok(LibraryItems::default()),
                lyrics: Vec::new(),
                latency: Duration::ZERO,
            },
        );
    });

    assert_eq!(shown_query(&opened.0), Some(NEWER_QUERY.to_owned()));
}

#[test]
fn the_footer_shows_the_library_size_and_the_search_time() {
    let mut opened = open();
    search(&mut opened);

    let stats = footer_stats(&opened.0);

    assert!(
        stats
            .as_deref()
            .is_some_and(|stats| stats.starts_with("12,482 songs · ") && stats.ends_with(" ms")),
        "{stats:?} shows {LIBRARY_TRACKS} tracks and the search time"
    );
}

#[test]
fn a_server_without_scan_status_shows_no_track_count() {
    let mut opened = open_with_connector(FakeConnector::with_library(
        FakeLibrary::without_scan_status(),
    ));
    search(&mut opened);

    let stats = footer_stats(&opened.0);

    assert!(
        stats
            .as_deref()
            .is_some_and(|stats| !stats.contains("songs")),
        "{stats:?} hides the track count"
    );
}

#[test]
fn a_late_search_reply_after_switching_server_is_dropped() {
    let mut opened = open();
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    opened.1.hold(PALETTE_SEARCH_TASK);
    type_chars(&mut opened.0, FINAL_QUERY);
    opened.1.advance(SEARCH_DEBOUNCE);
    opened.0.frame(0.0);
    assert!(opened.1.pending_named(PALETTE_SEARCH_TASK));
    let Some(old_owner) = opened.0.state.browser().map(|browser| browser.id) else {
        unreachable!("the library is open");
    };
    if let Some(browser) = opened.0.state.browser_mut()
        && let Some(task) = browser.palette.pending.take()
    {
        task.detach();
    }
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = opened.2.resume(server) else {
        unreachable!("the fixture session is available");
    };
    opened.0.update(move |shell, _| {
        crate::shell::library::open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            std::time::SystemTime::now(),
        );
    });
    opened.0.frame(0.0);
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    type_chars(&mut opened.0, OTHER_QUERY);
    opened.1.release();
    pump(&mut opened.0, &opened.1);

    let new_owner = opened.0.state.browser().map(|browser| browser.id);
    assert_ne!(new_owner, Some(old_owner));
    assert_eq!(search_requests(&opened.2), vec![FINAL_QUERY.to_owned()]);
    assert_eq!(shown_query(&opened.0), None);
    assert_eq!(typed(&opened.0).as_deref(), Some(OTHER_QUERY));
    assert_eq!(palette(&opened.0).and_then(|palette| palette.latency), None);

    type_text(&mut opened.0, &opened.1, "");
    assert_eq!(shown_query(&opened.0), Some(OTHER_QUERY.to_owned()));
    assert_eq!(
        search_requests(&opened.2),
        vec![FINAL_QUERY.to_owned(), OTHER_QUERY.to_owned()]
    );
}

#[test]
fn a_late_track_count_after_switching_server_is_dropped() {
    let mut opened = open();
    opened.1.hold(PALETTE_COUNT_TASK);
    opened.0.update(|shell, tx| {
        let _ = shell.open_command_palette(tx);
    });
    assert!(opened.1.pending_named(PALETTE_COUNT_TASK));
    if let Some(browser) = opened.0.state.browser_mut()
        && let Some(task) = browser.palette.counting.take()
    {
        task.detach();
    }
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = opened.2.resume(server) else {
        unreachable!("the fixture session is available");
    };
    opened.0.update(move |shell, _| {
        crate::shell::library::open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            std::time::SystemTime::now(),
        );
    });
    opened.1.release();
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    assert_eq!(
        palette(&opened.0).and_then(|palette| palette.track_count),
        None
    );
}

const COVER_AREA_NAME: &str = "command-palette";

fn cover_area() -> CoverArea {
    CoverArea::new(COVER_AREA_NAME)
}

fn shows_covers(runtime: &Runtime<Shell>) -> bool {
    runtime
        .state
        .browser()
        .is_some_and(|browser| browser.covers.shows(cover_area()))
}

fn shows_cover(runtime: &Runtime<Shell>, cover: &CoverArtId) -> bool {
    runtime.state.browser().is_some_and(|browser| {
        browser.covers.shows(cover_area()) && browser.covers.shows_cover(cover_area(), cover)
    })
}

fn cover_lyrics(line: &str) -> Lyrics {
    Lyrics::Synced(SyncedLyrics::new(
        vec![LyricLine::new(Duration::ZERO, line)],
        LyricsOffset::default(),
    ))
}

#[test]
fn result_covers_follow_the_filter_and_clear_on_close() {
    let mut opened = open();
    search(&mut opened);
    let cover = require_fixture(CoverArtId::try_from("cover-0").ok());
    assert!(shows_cover(&opened.0, &cover));

    press(&mut opened.0, Key::Tab, Mods::NONE);
    assert!(!shows_covers(&opened.0));

    press(&mut opened.0, Key::Tab, Mods::SHIFT);
    assert!(shows_cover(&opened.0, &cover));

    press(&mut opened.0, Key::Escape, Mods::NONE);
    assert!(!shows_covers(&opened.0));

    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    assert!(shows_cover(&opened.0, &cover));
    for _ in 0..FINAL_QUERY.len() {
        press(&mut opened.0, Key::Backspace, Mods::NONE);
    }
    assert_eq!(typed(&opened.0).as_deref(), Some(""));
    assert!(!shows_covers(&opened.0));
}

#[test]
fn a_new_query_loads_the_new_cover_in_the_same_lyrics_row() {
    let mut opened = open_with_connector(FakeConnector::with_library(FakeLibrary::default()));
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    let tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    let mut first = tracks[0].clone();
    first.title = "Alpha".to_owned();
    first.cover_art = Some(require_fixture(
        CoverArtId::try_from("palette-cover-a").ok(),
    ));
    let mut second = tracks[1].clone();
    second.title = "Beta".to_owned();
    second.cover_art = Some(require_fixture(
        CoverArtId::try_from("palette-cover-b").ok(),
    ));
    let cover_a = require_fixture(first.cover_art.clone());
    let cover_b = require_fixture(second.cover_art.clone());
    require_fixture(
        opened
            .2
            .lyrics
            .keep(&first, &cover_lyrics("alpha sky"))
            .ok(),
    );
    require_fixture(
        opened
            .2
            .lyrics
            .keep(&second, &cover_lyrics("beta rain"))
            .ok(),
    );

    search_for(&mut opened, "alpha");
    pump(&mut opened.0, &opened.1);
    assert!(shows_cover(&opened.0, &cover_a));
    assert!(
        opened
            .0
            .find(&format!("{LYRICS_ROW_PREFIX}-0-{cover_a}"))
            .is_some(),
        "the lyrics row cover key carries its cover id"
    );

    press(&mut opened.0, Key::Command('a'), Mods::CMD);
    type_text(&mut opened.0, &opened.1, "beta");
    pump(&mut opened.0, &opened.1);

    assert_eq!(typed(&opened.0).as_deref(), Some("beta"));
    assert!(shows_cover(&opened.0, &cover_b));
    assert!(!shows_cover(&opened.0, &cover_a));
    assert!(
        opened
            .0
            .state
            .browser()
            .is_some_and(|browser| browser.covers.image(&cover_b).is_some()),
        "the new cover loads for the same row"
    );
    assert!(
        opened
            .0
            .find(&format!("{LYRICS_ROW_PREFIX}-0-{cover_b}"))
            .is_some(),
        "the lyrics row key now carries the new cover id"
    );
}

#[test]
fn typing_that_only_arms_the_debounce_skips_the_shell_view() {
    let mut opened = open();
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    let stats = opened.0.retained_stats();
    reset_view_renders();

    press(&mut opened.0, Key::Text("j".to_owned()), Mods::NONE);

    assert_eq!(
        view_renders(),
        0,
        "typing that only arms the debounce skips the shell view"
    );
    let after = opened.0.retained_stats();
    assert_eq!(after.splices, stats.splices + 1);
    assert_eq!(after.fallbacks, stats.fallbacks);
    let shown = opened
        .0
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(PALETTE_INPUT_ID))
        .and_then(|element| element.text);
    assert_eq!(shown.as_deref(), Some("j"));

    type_text(&mut opened.0, &opened.1, "oni");
    assert_eq!(typed(&opened.0).as_deref(), Some(FINAL_QUERY));
    let stats = opened.0.retained_stats();
    reset_view_renders();
    press(&mut opened.0, Key::Text("x".to_owned()), Mods::NONE);
    assert_eq!(
        view_renders(),
        0,
        "typing over ready results skips the shell view"
    );
    let after = opened.0.retained_stats();
    assert_eq!(after.splices, stats.splices + 1);
    assert_eq!(after.fallbacks, stats.fallbacks);
    let shown = opened
        .0
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(PALETTE_INPUT_ID))
        .and_then(|element| element.text);
    assert_eq!(shown.as_deref(), Some("jonix"));
}
