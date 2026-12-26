use std::sync::Arc;
use std::time::Duration;

use loom_domain::{
    AlbumId, LibraryItems, PlaybackEvent, PlaybackQueue, PlaybackState, SearchQuery, Settings, Track,
};
use rune::{Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::CommandPalette;
use super::entries::{Entry, Filter};
use super::footer::stats_label;
use super::rows::{ALBUM_ROW_PREFIX, ARTIST_ROW_PREFIX, SONG_ROW_PREFIX, TOP_RESULT_ID};
use super::search::{PALETTE_COUNT_TASK, PALETTE_SEARCH_TASK, SEARCH_DEBOUNCE, Searched};
use super::view::PALETTE_INPUT_ID;
use crate::ServerConnector;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, LIBRARY_TRACKS, saved_server};
use crate::shell::album_page::FILTER_ID;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::sidebar::{LibraryView, SEARCH_BUTTON_ID};
use crate::shell::test_support::{
    albums_settings, click, library_runtime, open_album_page, open_library, pump, require_fixture,
    settle,
};
use crate::shell::{Page, Shell};

const FINAL_QUERY: &str = "joni";
const SLOW_QUERY: &str = "lem";
const LATER_TYPING: &str = "onade";
const NEWER_QUERY: &str = "lemonade";
const EXACT_TITLE: &str = "Track 2";
const SECOND_SONG: usize = 1;
pub(super) const FIRST_ALBUM: &str = "album-0";

pub(super) type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

pub(super) fn open() -> Opened {
    let Some((mut runtime, executor, connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    (runtime, executor, connector)
}

pub(super) fn open_with_connector(connector: FakeConnector) -> Opened {
    let connector = Arc::new(connector);
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some((mut runtime, executor)) = library_runtime(connection, albums_settings()) else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn open_album_page_for_test() -> Opened {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    (runtime, executor, connector)
}

pub(super) fn press(runtime: &mut Runtime<Shell>, key: Key, mods: Mods) {
    runtime.key(KeyEvent { key, mods });
    runtime.frame(0.0);
}

fn type_chars(runtime: &mut Runtime<Shell>, text: &str) {
    for letter in text.chars() {
        runtime.key(KeyEvent {
            key: Key::Text(letter.to_string()),
            mods: Mods::NONE,
        });
        runtime.frame(0.0);
    }
}

pub(super) fn type_text(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, text: &str) {
    type_chars(runtime, text);
    executor.advance(SEARCH_DEBOUNCE);
    pump(runtime, executor);
    runtime.frame(0.0);
}

pub(super) fn search_for(opened: &mut Opened, query: &str) {
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    type_text(&mut opened.0, &opened.1, query);
}

pub(super) fn search(opened: &mut Opened) {
    search_for(opened, FINAL_QUERY);
}

pub(super) fn start_playing(opened: &mut Opened) -> Vec<Track> {
    let Some(album) = AlbumId::try_from(FIRST_ALBUM).ok() else {
        unreachable!("the fixture album id is valid");
    };
    let Some(tracks) = FakeLibrary::tracks(&album).ok() else {
        unreachable!("the fixture album loads its tracks");
    };
    opened.0.update(|shell, _| shell.play_tracks(tracks.clone(), 0));
    let Some(first) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    opened.2.emit(PlaybackEvent::TrackStarted(first));
    opened
        .2
        .emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    opened.1.advance(EVENT_POLL_INTERVAL);
    pump(&mut opened.0, &opened.1);
    opened.0.frame(0.0);
    tracks
}

pub(super) fn palette(runtime: &Runtime<Shell>) -> Option<&CommandPalette> {
    runtime.state.browser().map(|browser| &browser.palette)
}

pub(super) fn is_open(runtime: &Runtime<Shell>) -> bool {
    palette(runtime).is_some_and(|palette| palette.open)
}

pub(super) fn shown_query(runtime: &Runtime<Shell>) -> Option<String> {
    palette(runtime)
        .and_then(|palette| palette.shown_query())
        .map(ToString::to_string)
}

pub(super) fn typed(runtime: &Runtime<Shell>) -> Option<String> {
    palette(runtime).map(|palette| palette.input.text.clone())
}

pub(super) fn selected_entry(runtime: &Runtime<Shell>) -> Option<Entry> {
    let palette = palette(runtime)?;
    palette.entries().get(palette.selected).copied()
}

fn footer_stats(runtime: &Runtime<Shell>) -> Option<String> {
    let palette = palette(runtime)?;
    stats_label(palette.track_count, palette.latency)
}

pub(super) fn shows(runtime: &mut Runtime<Shell>, key: &str) -> bool {
    runtime.frame(0.0);
    runtime.find(key).is_some()
}

fn input_focused(runtime: &Runtime<Shell>) -> Option<bool> {
    Some(runtime.presented_focus_key() == Some(PALETTE_INPUT_ID))
}

fn album_filter_focused(runtime: &Runtime<Shell>) -> Option<bool> {
    Some(runtime.presented_focus_key() == Some(FILTER_ID))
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
fn the_search_shortcut_opens_the_palette_and_escape_returns_focus_to_the_page() {
    let mut opened = open_album_page_for_test();
    click(&mut opened.0, FILTER_ID);
    assert_eq!(album_filter_focused(&opened.0), Some(true));

    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    assert!(is_open(&opened.0), "the shortcut opens the palette");
    assert_eq!(input_focused(&opened.0), Some(true));

    press(&mut opened.0, Key::Escape, Mods::NONE);

    assert!(!is_open(&opened.0), "escape closes the palette");
    assert_eq!(album_filter_focused(&opened.0), Some(true));
}

#[test]
fn the_sidebar_button_opens_the_palette_and_a_click_outside_closes_it() {
    let mut opened = open();

    click(&mut opened.0, SEARCH_BUTTON_ID);
    assert!(is_open(&opened.0), "the sidebar button opens the palette");
    assert!(
        opened.0.presented(PALETTE_INPUT_ID).is_some(),
        "the palette input shows"
    );

    click(&mut opened.0, LibraryView::Artists.entry_id());

    assert!(!is_open(&opened.0), "a click outside closes the palette");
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
fn arrow_keys_move_the_selection_and_not_the_text_cursor() {
    let mut opened = open();
    search(&mut opened);
    let state = require_fixture(palette(&opened.0));
    let before = (state.input.anchor, state.input.focus);
    assert_eq!(selected_entry(&opened.0), Some(Entry::Song(0)));

    press(&mut opened.0, Key::Down, Mods::NONE);

    assert_eq!(selected_entry(&opened.0), Some(Entry::Song(1)));
    let state = require_fixture(palette(&opened.0));
    assert_eq!((state.input.anchor, state.input.focus), before);
    assert_eq!(typed(&opened.0).as_deref(), Some(FINAL_QUERY));

    press(&mut opened.0, Key::Up, Mods::NONE);

    assert_eq!(selected_entry(&opened.0), Some(Entry::Song(0)));
    let state = require_fixture(palette(&opened.0));
    assert_eq!((state.input.anchor, state.input.focus), before);
}

#[test]
fn playback_shortcuts_do_not_fire_while_typing_in_the_palette() {
    let mut opened = open();
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    let before = opened.2.player.commands().len();

    press(&mut opened.0, Key::Text(" ".to_owned()), Mods::NONE);
    press(&mut opened.0, Key::Down, Mods::CMD);
    press(&mut opened.0, Key::Right, Mods::CMD);
    press(
        &mut opened.0,
        Key::Text("m".to_owned()),
        Mods {
            shift: true,
            ..Mods::CMD
        },
    );

    assert_eq!(
        opened.2.player.commands().len(),
        before,
        "the focused palette input keeps playback shortcuts"
    );
    assert_eq!(typed(&opened.0).as_deref(), Some(" "));
}

#[test]
fn clicking_the_top_result_plays_the_exact_title() {
    let mut opened = open();
    search_for(&mut opened, EXACT_TITLE);

    click(&mut opened.0, TOP_RESULT_ID);

    let played = opened
        .2
        .player
        .commands()
        .into_iter()
        .find_map(|command| match command {
            loom_audio::Command::Play(queue) => queue.current().map(|track| track.title.clone()),
            _ => None,
        });
    assert_eq!(played.as_deref(), Some(EXACT_TITLE));
}

#[test]
fn clicking_a_song_plays_it_and_closes_the_palette() {
    let mut opened = open();
    search(&mut opened);

    click(&mut opened.0, &format!("{SONG_ROW_PREFIX}-{SECOND_SONG}"));

    let expected = FakeLibrary::search_results()
        .ok()
        .and_then(|items| PlaybackQueue::new(items.tracks, SECOND_SONG).ok());
    assert!(expected.is_some(), "the expected queue is valid");
    assert_eq!(
        opened.2.player.commands(),
        expected
            .map(loom_audio::Command::Play)
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert!(!is_open(&opened.0), "playing a song closes the palette");
}

#[test]
fn album_and_artist_results_open_their_pages() {
    let mut opened = open();
    search(&mut opened);

    click(&mut opened.0, &format!("{ALBUM_ROW_PREFIX}-0"));
    assert!(
        opened
            .0
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some())
    );

    search(&mut opened);
    click(&mut opened.0, &format!("{ARTIST_ROW_PREFIX}-0"));
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
    let artist = opened
        .0
        .state
        .browser()
        .and_then(|browser| browser.artist.as_ref())
        .map(|page| (page.artist.as_ref().to_owned(), page.title.clone()));
    assert_eq!(
        artist,
        Some(("artist-0".to_owned(), Some("Artist 0".to_owned())))
    );
}

#[test]
fn tab_moves_from_all_to_songs_and_keeps_the_query() {
    let mut opened = open();
    search(&mut opened);
    assert!(shows(&mut opened.0, &format!("{ALBUM_ROW_PREFIX}-0")));

    press(&mut opened.0, Key::Tab, Mods::NONE);

    let state = palette(&opened.0).map(|palette| (palette.filter, palette.input.text.clone()));
    assert_eq!(state, Some((Filter::Songs, FINAL_QUERY.to_owned())));
    assert!(shows(&mut opened.0, &format!("{SONG_ROW_PREFIX}-0")));
    assert!(!shows(&mut opened.0, &format!("{ALBUM_ROW_PREFIX}-0")));
    assert!(!shows(&mut opened.0, &format!("{ARTIST_ROW_PREFIX}-0")));

    press(&mut opened.0, Key::Tab, Mods::SHIFT);
    assert_eq!(
        palette(&opened.0).map(|palette| palette.filter),
        Some(Filter::All)
    );
}

#[test]
fn clicking_a_chip_selects_its_filter() {
    let mut opened = open();
    search(&mut opened);

    click(&mut opened.0, Filter::Artists.chip_id());

    assert_eq!(
        palette(&opened.0).map(|palette| palette.filter),
        Some(Filter::Artists)
    );
    assert!(is_open(&opened.0));
    assert!(shows(&mut opened.0, &format!("{ARTIST_ROW_PREFIX}-0")));
    assert!(!shows(&mut opened.0, &format!("{SONG_ROW_PREFIX}-0")));
}

#[test]
fn down_from_the_last_song_moves_to_the_first_album_and_enter_opens_it() {
    let mut opened = open();
    search(&mut opened);
    let songs = palette(&opened.0).map_or(0, |palette| {
        palette
            .entries()
            .iter()
            .filter(|entry| matches!(entry, Entry::Song(_)))
            .count()
    });
    assert!(songs > 1, "the results list several songs");
    for _ in 1..songs {
        press(&mut opened.0, Key::Down, Mods::NONE);
    }
    assert_eq!(selected_entry(&opened.0), Some(Entry::Song(songs - 1)));

    press(&mut opened.0, Key::Down, Mods::NONE);
    assert_eq!(selected_entry(&opened.0), Some(Entry::Album(0)));

    press(&mut opened.0, Key::Enter, Mods::NONE);
    assert!(
        opened
            .0
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some())
    );
    assert!(!is_open(&opened.0), "opening the album closes the palette");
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
    let mut opened =
        open_with_connector(FakeConnector::with_library(FakeLibrary::without_scan_status()));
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
    if let Some(browser) = opened.0.state.browser_mut() {
        if let Some(task) = browser.palette.pending.take() {
            task.detach();
        }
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

    let new_owner = opened.0.state.browser().map(|browser| browser.id);
    assert_ne!(new_owner, Some(old_owner));
    assert_eq!(search_requests(&opened.2), vec![FINAL_QUERY.to_owned()]);
    assert_eq!(shown_query(&opened.0), None);
    assert_eq!(
        palette(&opened.0).and_then(|palette| palette.latency),
        None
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
    if let Some(browser) = opened.0.state.browser_mut() {
        if let Some(task) = browser.palette.counting.take() {
            task.detach();
        }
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

mod actions;
mod entrance;
mod layout;
mod lyrics;
