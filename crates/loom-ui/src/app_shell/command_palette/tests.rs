mod actions;
mod entrance;
mod layout;
mod lyrics;

use std::sync::Arc;
use std::time::Duration;

use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, ElementId, Entity, Focusable, TestAppContext};
use loom_audio::Command;
use loom_domain::{LibraryItems, PlaybackQueue, SearchQuery};

use super::CommandPalette;
use super::entries::Entry;
use super::entries::Filter;
use super::footer::stats_label;
use super::rows::{ALBUM_ROW_PREFIX, ARTIST_ROW_PREFIX, SONG_ROW_PREFIX, TOP_RESULT_ID};
use super::search::{SEARCH_DEBOUNCE, Searched};
use super::view::INPUT_ID;
use crate::app_shell::album_detail::FILTER_ID;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::sidebar::{LibraryView, SEARCH_BUTTON_ID};
use crate::app_shell::test_support::{
    FakeConnector, FakeLibrary, LIBRARY_TRACKS, OpenedAlbum, click, open_first_album, open_shell,
    saved_server,
};
use crate::app_shell::{AppShell, Screen};
use crate::keymap::{
    CLOSE_PALETTE_KEYS, FOCUS_SEARCH_KEYS, NEXT_FILTER_KEYS, NEXT_RESULT_KEYS, PREVIOUS_FILTER_KEYS,
};

const FINAL_QUERY: &str = "joni";
const SLOW_QUERY: &str = "lem";
const LATER_TYPING: &str = "onade";
const NEWER_QUERY: &str = "lemonade";
const EXACT_TITLE: &str = "Track 2";
const SECOND_SONG: usize = 1;

pub(super) struct Opened {
    pub(super) window: AnyWindowHandle,
    pub(super) shell: Entity<AppShell>,
    pub(super) connector: Arc<FakeConnector>,
}

impl Opened {
    pub(super) fn palette(&self, cx: &TestAppContext) -> Option<Entity<CommandPalette>> {
        cx.read(|cx| self.shell.read(cx).command_palette())
    }

    pub(super) fn is_open(&self, cx: &TestAppContext) -> bool {
        self.palette(cx)
            .is_some_and(|palette| cx.read(|cx| palette.read(cx).is_open()))
    }

    fn shown_query(&self, cx: &TestAppContext) -> Option<String> {
        let palette = self.palette(cx)?;
        cx.read(|cx| palette.read(cx).shown_query().map(ToString::to_string))
    }

    pub(super) fn press(&self, cx: &mut TestAppContext, keys: &str) -> Option<()> {
        cx.update_window(self.window, |_, window, cx| {
            window.render_frame(cx);
            window.press(keys, cx);
        })
        .ok()?;
        cx.run_until_parked();
        Some(())
    }

    pub(super) fn browser_shows<T>(
        &self,
        cx: &TestAppContext,
        check: impl Fn(&crate::app_shell::library::Browser) -> T,
    ) -> Option<T> {
        cx.read(|cx| match &self.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(check(browser)),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }
}

impl From<OpenedAlbum> for Opened {
    fn from(opened: OpenedAlbum) -> Self {
        Self {
            window: opened.window,
            shell: opened.shell,
            connector: opened.connector,
        }
    }
}

pub(super) fn open_library(cx: &mut TestAppContext) -> Option<Opened> {
    open_library_with(cx, FakeConnector::default())
}

fn open_library_with(cx: &mut TestAppContext, connector: FakeConnector) -> Option<Opened> {
    let connector = Arc::new(connector);
    let server = saved_server().ok()?;
    let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
    cx.run_until_parked();
    Some(Opened {
        window,
        shell,
        connector,
    })
}

pub(super) fn type_text(opened: &Opened, cx: &mut TestAppContext, text: &str) -> Option<()> {
    for letter in text.chars() {
        cx.update_window(opened.window, |_, window, cx| {
            window.input(&letter.to_string(), cx);
        })
        .ok()?;
        cx.run_until_parked();
    }
    cx.executor().advance_clock(SEARCH_DEBOUNCE);
    cx.run_until_parked();
    Some(())
}

pub(super) fn search_for(opened: &Opened, cx: &mut TestAppContext, query: &str) -> Option<()> {
    opened.press(cx, FOCUS_SEARCH_KEYS)?;
    type_text(opened, cx, query)
}

pub(super) fn search(opened: &Opened, cx: &mut TestAppContext) -> Option<()> {
    search_for(opened, cx, FINAL_QUERY)
}

fn album_filter_focused(opened: &Opened, cx: &mut TestAppContext) -> Option<bool> {
    let page = opened.browser_shows(cx, |browser| {
        browser.album.as_ref().map(|(page, _)| page.clone())
    })??;
    cx.update_window(opened.window, |_, window, cx| {
        page.read(cx)
            .filter()
            .map(|filter| filter.read(cx).focus_handle(cx).is_focused(window))
    })
    .ok()?
}

fn input_focused(opened: &Opened, cx: &mut TestAppContext) -> Option<bool> {
    let palette = opened.palette(cx)?;
    cx.update_window(opened.window, |_, window, cx| {
        palette.read(cx).input_focus(cx).is_focused(window)
    })
    .ok()
}

#[gpui::test]
fn the_search_shortcut_opens_the_palette_and_escape_returns_focus_to_the_page(
    cx: &mut TestAppContext,
) {
    let opened = open_first_album(cx).map(Opened::from);
    assert!(opened.is_some(), "the album opens");
    let Some(opened) = opened else { return };
    assert!(click(cx, opened.window, FILTER_ID).is_some());
    assert_eq!(album_filter_focused(&opened, cx), Some(true));

    assert!(opened.press(cx, FOCUS_SEARCH_KEYS).is_some());

    assert!(opened.is_open(cx), "the shortcut opens the palette");
    assert_eq!(input_focused(&opened, cx), Some(true));

    assert!(opened.press(cx, CLOSE_PALETTE_KEYS).is_some());

    assert!(!opened.is_open(cx), "escape closes the palette");
    assert_eq!(album_filter_focused(&opened, cx), Some(true));
}

#[gpui::test]
fn the_sidebar_button_opens_the_palette_and_a_click_outside_closes_it(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    assert!(click(cx, opened.window, SEARCH_BUTTON_ID).is_some());
    assert!(opened.is_open(cx), "the sidebar button opens the palette");
    assert!(
        cx.update_window(opened.window, |_, window, _| window
            .try_find(INPUT_ID)
            .is_some())
            .unwrap_or_default()
    );

    assert!(click(cx, opened.window, LibraryView::Artists.entry_id()).is_some());

    assert!(!opened.is_open(cx), "a click outside closes the palette");
}

#[gpui::test]
fn typing_quickly_searches_only_for_the_final_query(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    assert!(search(&opened, cx).is_some());

    assert_eq!(
        opened
            .connector
            .library
            .search_requests()
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        vec![FINAL_QUERY.to_owned()]
    );
    assert_eq!(opened.shown_query(cx), Some(FINAL_QUERY.to_owned()));
}

#[gpui::test]
fn a_slow_response_for_an_older_query_does_not_replace_newer_results(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    let Some(palette) = opened.palette(cx) else {
        return;
    };
    assert!(search_for(&opened, cx, SLOW_QUERY).is_some());
    let slow_generation = cx.read(|cx| palette.read(cx).generation);
    assert!(type_text(&opened, cx, LATER_TYPING).is_some());
    let slow = SearchQuery::try_from(SLOW_QUERY);
    assert!(slow.is_ok(), "the slow query is valid");
    let Ok(slow) = slow else { return };

    cx.update(|cx| {
        palette.update(cx, |palette, cx| {
            let searched = Searched {
                result: Ok(LibraryItems::default()),
                lyrics: Vec::new(),
                latency: Duration::ZERO,
            };
            palette.finish_search(slow_generation, slow, searched, cx);
        });
    });

    assert_eq!(opened.shown_query(cx), Some(NEWER_QUERY.to_owned()));
}

#[gpui::test]
fn clicking_the_top_result_plays_the_exact_title(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search_for(&opened, cx, EXACT_TITLE).is_some());

    assert!(click(cx, opened.window, TOP_RESULT_ID).is_some());

    let played = opened
        .connector
        .player
        .commands()
        .into_iter()
        .find_map(|command| match command {
            Command::Play(queue) => queue.current().map(|track| track.title.clone()),
            _ => None,
        });
    assert_eq!(played.as_deref(), Some(EXACT_TITLE));
}

#[gpui::test]
fn clicking_a_song_plays_it_and_closes_the_palette(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());

    assert!(click(cx, opened.window, (SONG_ROW_PREFIX, SECOND_SONG)).is_some());

    let expected = FakeLibrary::search_results()
        .ok()
        .and_then(|items| PlaybackQueue::new(items.tracks, SECOND_SONG).ok());
    assert!(expected.is_some(), "the expected queue is valid");
    assert_eq!(
        opened.connector.player.commands(),
        expected.map(Command::Play).into_iter().collect::<Vec<_>>()
    );
    assert!(!opened.is_open(cx), "playing a song closes the palette");
}

#[gpui::test]
fn album_and_artist_results_open_their_pages(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());

    assert!(click(cx, opened.window, (ALBUM_ROW_PREFIX, 0_usize)).is_some());
    assert_eq!(
        opened.browser_shows(cx, |browser| browser.album.is_some()),
        Some(true)
    );

    assert!(search(&opened, cx).is_some());
    assert!(click(cx, opened.window, (ARTIST_ROW_PREFIX, 0_usize)).is_some());
    let artist = opened
        .browser_shows(cx, |browser| {
            browser.artist.as_ref().map(|(page, _)| page.clone())
        })
        .flatten();
    assert_eq!(
        artist.map(|page| cx.read(|cx| page.read(cx).album_count())),
        Some(1)
    );
}

pub(super) fn shows(opened: &Opened, cx: &mut TestAppContext, id: impl Into<ElementId>) -> bool {
    let id = id.into();
    cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap_or_default()
}

#[gpui::test]
fn tab_moves_from_all_to_songs_and_keeps_the_query(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());
    assert!(shows(&opened, cx, (ALBUM_ROW_PREFIX, 0_usize)));

    assert!(opened.press(cx, NEXT_FILTER_KEYS).is_some());

    let palette = opened.palette(cx);
    let state = palette.map(|palette| {
        cx.read(|cx| {
            let palette = palette.read(cx);
            (palette.filter, palette.input.read(cx).value().to_string())
        })
    });
    assert_eq!(state, Some((Filter::Songs, FINAL_QUERY.to_owned())));
    assert!(shows(&opened, cx, (SONG_ROW_PREFIX, 0_usize)));
    assert!(!shows(&opened, cx, (ALBUM_ROW_PREFIX, 0_usize)));
    assert!(!shows(&opened, cx, (ARTIST_ROW_PREFIX, 0_usize)));

    assert!(opened.press(cx, PREVIOUS_FILTER_KEYS).is_some());
    assert_eq!(
        opened
            .palette(cx)
            .map(|palette| cx.read(|cx| palette.read(cx).filter)),
        Some(Filter::All)
    );
}

#[gpui::test]
fn clicking_a_chip_selects_its_filter(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());

    assert!(click(cx, opened.window, Filter::Artists.chip_id()).is_some());

    assert!(shows(&opened, cx, (ARTIST_ROW_PREFIX, 0_usize)));
    assert!(!shows(&opened, cx, (SONG_ROW_PREFIX, 0_usize)));
}

fn selected_entry(opened: &Opened, cx: &TestAppContext) -> Option<Entry> {
    let palette = opened.palette(cx)?;
    cx.read(|cx| {
        let palette = palette.read(cx);
        palette.entries().get(palette.selected).copied()
    })
}

fn footer_stats(opened: &Opened, cx: &TestAppContext) -> Option<String> {
    let palette = opened.palette(cx)?;
    cx.read(|cx| {
        let palette = palette.read(cx);
        stats_label(palette.track_count, palette.latency)
    })
}

#[gpui::test]
fn down_from_the_last_song_moves_to_the_first_album_and_enter_opens_it(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());
    let palette = opened.palette(cx);
    let songs = palette.map_or(0, |palette| {
        cx.read(|cx| {
            palette
                .read(cx)
                .entries()
                .iter()
                .filter(|entry| matches!(entry, Entry::Song(_)))
                .count()
        })
    });
    assert!(songs > 1, "the results list several songs");
    for _ in 1..songs {
        assert!(opened.press(cx, NEXT_RESULT_KEYS).is_some());
    }
    assert_eq!(selected_entry(&opened, cx), Some(Entry::Song(songs - 1)));

    assert!(opened.press(cx, NEXT_RESULT_KEYS).is_some());
    assert_eq!(selected_entry(&opened, cx), Some(Entry::Album(0)));

    assert!(opened.press(cx, "enter").is_some());
    assert_eq!(
        opened.browser_shows(cx, |browser| browser.album.is_some()),
        Some(true)
    );
    assert!(!opened.is_open(cx), "opening the album closes the palette");
}

#[gpui::test]
fn the_footer_shows_the_library_size_and_the_search_time(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());

    let stats = footer_stats(&opened, cx);

    assert!(
        stats
            .as_deref()
            .is_some_and(|stats| stats.starts_with("12,482 TRACKS · ") && stats.ends_with(" MS")),
        "{stats:?} shows {LIBRARY_TRACKS} tracks and the search time"
    );
}

#[gpui::test]
fn a_server_without_scan_status_shows_no_track_count(cx: &mut TestAppContext) {
    let opened = open_library_with(
        cx,
        FakeConnector::with_library(FakeLibrary::without_scan_status()),
    );
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());

    let stats = footer_stats(&opened, cx);

    assert!(
        stats
            .as_deref()
            .is_some_and(|stats| !stats.contains("TRACKS")),
        "{stats:?} hides the track count"
    );
}
