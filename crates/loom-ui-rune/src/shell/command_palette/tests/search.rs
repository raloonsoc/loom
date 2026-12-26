use std::time::Duration;

use loom_domain::{LibraryItems, SearchQuery};
use rune::{Key, Mods};

use super::super::footer::stats_label;
use super::super::search::{PALETTE_COUNT_TASK, PALETTE_SEARCH_TASK, SEARCH_DEBOUNCE, Searched};
use super::{
    FINAL_QUERY, open, open_with_connector, palette, press, search, search_for, shown_query,
    type_chars, type_text, typed,
};
use crate::ServerConnector;
use crate::fixtures::{FakeConnector, FakeLibrary, LIBRARY_TRACKS, saved_server};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{pump, require_fixture, settle};
use crate::shell::{Page, Shell};
use rune::Runtime;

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
            .is_some_and(|stats| stats.starts_with("12,482 TRACKS · ") && stats.ends_with(" MS")),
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
            .is_some_and(|stats| !stats.contains("TRACKS")),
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
    opened.0.update(|shell, _| {
        let _ = shell.open_command_palette();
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
