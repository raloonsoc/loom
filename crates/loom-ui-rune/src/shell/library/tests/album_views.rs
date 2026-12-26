use std::sync::Arc;

use loom_domain::{AlbumLayout, AlbumSort, Decade};
use loom_subsonic::AlbumListType;
use rune::{Key, KeyEvent, Mods};

use super::{albums_scroll_key, albums_settings, open_albums, scroll_y, wheel};
use crate::fixtures::captures::{
    ALBUM_SCROLL_OFFSET, album_order_cases, library_with_album_orders,
};
use crate::fixtures::{
    FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, MIX_SONGS, MemorySettings, saved_server,
};
use crate::shell::action_menu::MENU_KEY;
use crate::shell::test_support::{click, manual_runtime, pump, settle};
use crate::shell::{AlbumFilter, Startup};

const GRID: &str = "album-grid";
const LIST: &str = "album-list";
const GRID_BUTTON: &str = "album-layout-grid";
const LIST_BUTTON: &str = "album-layout-list";
const SORT_BUTTON: &str = "album-sort";
const SORT_MENU: &str = "album-sort-menu";
const ALBUMS: usize = 40;

#[test]
fn the_sort_menu_loads_and_displays_all_five_gpui_orders() {
    let connector = Arc::new(FakeConnector::with_library(library_with_album_orders()));
    let store = Arc::new(MemorySettings::default());
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let startup = Startup {
        saved_server: Some(server),
        settings: albums_settings(),
        output_device: None,
    };
    let (mut runtime, executor) = manual_runtime(startup, connector.clone(), store.clone());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let cases = album_order_cases();
    for position in [1, 2, 3, 4, 0] {
        let (sort, request, order) = &cases[position];
        click(&mut runtime, SORT_BUTTON);
        click(&mut runtime, &format!("album-sort-option-{position}"));
        pump(&mut runtime, &executor);
        assert_eq!(connector.library.album_requests().last(), Some(request));
        assert_eq!(
            store.saved().map(|settings| settings.album_sort),
            Some(*sort)
        );
        assert!(runtime.presented(SORT_MENU).is_none());
        let positions = order.map(|index| {
            let Some((rect, _)) = runtime.presented(&format!("album-{index}")) else {
                unreachable!("the sorted album is visible");
            };
            rect[0]
        });
        assert!(
            positions.windows(2).all(|pair| pair[0] < pair[1]),
            "{sort:?}: {positions:?}"
        );
    }
}

#[test]
fn the_keyboard_can_confirm_and_dismiss_the_sort_menu() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, SORT_BUTTON);
    for key in [Key::Down, Key::Enter] {
        runtime.key(KeyEvent {
            key,
            mods: Mods::default(),
        });
        runtime.frame(0.0);
    }
    pump(&mut runtime, &executor);
    assert_eq!(runtime.state.settings.album_sort, AlbumSort::Artist);
    let requests = connector.library.album_requests();
    click(&mut runtime, SORT_BUTTON);
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert!(runtime.presented(SORT_MENU).is_none());
    assert_eq!(connector.library.album_requests(), requests);
}

#[test]
fn toggling_layout_resets_scroll_and_hides_the_buttons_in_album_detail() {
    let Some((mut runtime, _, _)) = open_albums(FakeLibrary::with_albums(ALBUMS)) else {
        unreachable!("the test setup is available");
    };
    let Some(scroll) = albums_scroll_key(&runtime) else {
        unreachable!("the test setup is available");
    };
    wheel(&mut runtime, -150.0);
    assert!(scroll_y(&runtime, &scroll) > 0.0);
    click(&mut runtime, LIST_BUTTON);
    assert_eq!(runtime.state.settings.album_layout, AlbumLayout::List);
    assert_eq!(scroll_y(&runtime, &scroll), 0.0);
    assert!(runtime.presented(LIST).is_some());
    assert!(runtime.presented(GRID).is_none());
    click(&mut runtime, "album-0");
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some())
    );
    assert!(runtime.presented(LIST_BUTTON).is_none());
    click(&mut runtime, "title-bar-root");
    click(&mut runtime, GRID_BUTTON);
    assert_eq!(runtime.state.settings.album_layout, AlbumLayout::Grid);
    assert!(runtime.presented(GRID).is_some());
}

#[test]
fn decades_are_newest_first_and_open_the_same_year_range_as_gpui() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::with_albums(ALBUMS))
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "sidebar-years");
    settle(&mut runtime);
    let tiles = ["1990s", "1980s", "1970s", "1960s"].map(|decade| {
        let Some((rect, _)) = runtime.presented(decade) else {
            unreachable!("the decade is visible");
        };
        rect[0]
    });
    assert!(tiles.windows(2).all(|pair| pair[0] < pair[1]));
    click(&mut runtime, "1970s");
    pump(&mut runtime, &executor);
    let decade = Decade::containing(1970);
    assert_eq!(
        connector.library.album_requests().last(),
        Some(&AlbumListType::ByYear(decade.years()))
    );
    let filtered = runtime
        .state
        .browser()
        .and_then(|browser| browser.filtered.as_ref());
    assert_eq!(
        filtered.map(|page| &page.filter),
        Some(&AlbumFilter::Decade(decade))
    );
    assert!(runtime.presented(GRID).is_some());
    assert!(runtime.presented(SORT_BUTTON).is_none());
    assert!(runtime.presented(LIST_BUTTON).is_none());
}

#[test]
fn a_full_grid_keeps_the_same_card_width_and_restores_the_gpui_pixel_offset() {
    let Some((mut runtime, _, _)) = open_albums(FakeLibrary::with_albums(ALBUMS)) else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport((1280.0, 800.0), 2.0);
    settle(&mut runtime);
    let Some((first, _)) = runtime.presented("album-0") else {
        unreachable!("the first album is visible");
    };
    let Some((last, _)) = runtime.presented("album-4") else {
        unreachable!("the fifth album is visible");
    };
    let Some((next, _)) = runtime.presented("album-5") else {
        unreachable!("the second row is visible");
    };
    assert!((first[0] - 272.0).abs() <= 0.5);
    assert!((last[0] + last[2] - 1240.0).abs() <= 0.5);
    assert!((next[1] - first[1] - 257.0).abs() <= 0.5);
    let Some(key) = albums_scroll_key(&runtime) else {
        unreachable!("the test setup is available");
    };
    let scroll = key.clone();
    runtime.update(move |_, tx| tx.scroll_to_instant(scroll, 0.0, ALBUM_SCROLL_OFFSET));
    runtime.frame(0.0);
    assert_eq!(scroll_y(&runtime, &key), f64::from(ALBUM_SCROLL_OFFSET));
    click(&mut runtime, "album-5");
    settle(&mut runtime);
    click(&mut runtime, "title-bar-root");
    assert_eq!(scroll_y(&runtime, &key), f64::from(ALBUM_SCROLL_OFFSET));
}

#[test]
fn shuffle_library_queues_the_random_songs_returned_by_the_server() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "shuffle-library");
    pump(&mut runtime, &executor);
    let queued = connector.player.commands().into_iter().find_map(|command| {
        if let loom_audio::Command::Play(queue) = command {
            Some(queue)
        } else {
            None
        }
    });
    let Some(queue) = queued else {
        unreachable!("the shuffle starts playback");
    };
    let tracks: Vec<_> = queue
        .current()
        .into_iter()
        .chain(queue.upcoming())
        .collect();
    assert_eq!(tracks.len(), MIX_SONGS);
    assert!(tracks.iter().all(|track| {
        track
            .artists
            .display
            .as_deref()
            .is_some_and(|artist| artist.starts_with(MIX_ARTIST_PREFIX))
    }));
}

#[test]
fn grid_fetches_visible_covers_and_reuses_them_after_scrolling_back() {
    let total = 120;
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::with_albums(total))
    else {
        unreachable!("the test setup is available");
    };
    let initial = connector.library.cover_fetches();
    assert!(!initial.is_empty());
    assert!(initial.len() < total);
    wheel(&mut runtime, -900.0);
    pump(&mut runtime, &executor);
    let scrolled = connector.library.cover_fetches();
    assert!(scrolled.len() > initial.len());
    assert!(scrolled.len() < total);
    wheel(&mut runtime, 900.0);
    pump(&mut runtime, &executor);
    assert!(
        connector
            .library
            .cover_fetches()
            .values()
            .all(|count| *count == 1)
    );
}

#[test]
fn a_right_click_on_an_album_opens_its_menu_in_both_layouts() {
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    for button in [GRID_BUTTON, LIST_BUTTON] {
        click(&mut runtime, button);
        pump(&mut runtime, &executor);
        let Some(([x, y, w, h], _)) = runtime.presented("album-0") else {
            unreachable!("the first album is visible");
        };
        runtime.secondary_down(x + w / 2.0, y + h / 2.0);
        runtime.secondary_up(x + w / 2.0, y + h / 2.0);
        settle(&mut runtime);
        assert!(runtime.presented(MENU_KEY).is_some(), "{button}");
        runtime.key(KeyEvent {
            key: Key::Escape,
            mods: Mods::default(),
        });
        settle(&mut runtime);
        assert!(runtime.presented(MENU_KEY).is_none());
        assert!(runtime.state.browser().is_some_and(|b| b.album.is_none()));
    }
}
