use std::sync::Arc;
use std::time::SystemTime;

use loom_domain::{AlbumId, AlbumLayout, AlbumSort, ArtistId, CoverArtId, Decade, PlaylistId};
use loom_subsonic::AlbumListType;
use rune::{Key, KeyEvent, Mods};

use super::{
    albums_scroll_key, albums_settings, browser, manual_albums, open_albums, press_f5, scroll_y,
    wheel,
};
use crate::CoverArea;
use crate::ServerConnector;
use crate::fixtures::captures::{
    ALBUM_SCROLL_OFFSET, album_order_cases, library_with_album_orders,
};
use crate::fixtures::{
    FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, MIX_SONGS, MemorySettings, saved_server,
};
use crate::shell::action_menu::MENU_KEY;
use crate::shell::test_support::{
    click, manual_runtime, pump, require_fixture, settle, view_renders,
};
use crate::shell::{AlbumFilter, Browser, LibraryView, Page, Startup};

type OpenRoute = fn(&mut crate::Shell, AlbumId, ArtistId, PlaylistId, &mut rune::Tx);

fn has_text(runtime: &rune::Runtime<crate::Shell>, expected: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

const MANY_ALBUMS: usize = 1_000;
const ALBUMS_PER_TURN: usize = 10;
const WHEEL_TURN: f32 = -900.0;
const LAST_COVER: &str = "cover-999";
const STANDARD_COVER_SIDE: u32 = 400;
const GRID: &str = "album-grid";
const LIST: &str = "album-list";
const GRID_BUTTON: &str = "album-layout-grid";
const LIST_BUTTON: &str = "album-layout-list";
const SORT_BUTTON: &str = "album-sort";
const SORT_MENU: &str = "album-sort-menu";
const COVER_GRID: &str = "album-grid";
const COVER_LIST: &str = "album-list";
const ALBUMS: usize = 40;

mod cards;
mod playing;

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
        updater: None,
        media: None,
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
    assert!((first[0] - 280.0).abs() <= 0.5);
    assert!((last[0] + last[2] - 1240.0).abs() <= 0.5);
    assert!((next[1] - first[1] - 245.0).abs() <= 0.5);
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
fn scrolling_a_thousand_albums_never_asks_for_a_large_cover() {
    let (mut runtime, executor, connector) =
        require_fixture(open_albums(FakeLibrary::with_albums(MANY_ALBUMS)));
    for _ in 0..MANY_ALBUMS / ALBUMS_PER_TURN {
        wheel(&mut runtime, WHEEL_TURN);
        pump(&mut runtime, &executor);
    }
    let asked = connector.library.cover_sizes();
    let last = require_fixture(CoverArtId::try_from(LAST_COVER).ok());
    assert!(
        asked.iter().any(|(id, _)| *id == last),
        "the grid reaches its end"
    );
    assert!(
        asked
            .iter()
            .all(|(_, size)| size.get() == STANDARD_COVER_SIDE)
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

#[test]
fn leaving_the_album_list_hides_its_cover_area() {
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::with_albums(ALBUMS)) else {
        unreachable!("the test setup is available");
    };
    let Some(page) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Albums))
        .map(|page| page.id.value())
    else {
        unreachable!("the albums page is present");
    };
    let grid_area = CoverArea::owned(COVER_GRID, page);
    let list_area = CoverArea::owned(COVER_LIST, page);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(grid_area)),
        "the grid shows its covers"
    );
    click(&mut runtime, LIST_BUTTON);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(grid_area)),
        "the grid forgets its covers when the list replaces it"
    );
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(list_area)),
        "the list shows its covers"
    );
    click(&mut runtime, "album-0");
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(list_area)),
        "the list forgets its covers when the album page replaces it"
    );
}

#[test]
fn a_filtered_list_replaces_the_cover_area_without_forgetting_the_new_covers() {
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::with_albums(ALBUMS)) else {
        unreachable!("the test setup is available");
    };
    let Some(old_page) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Albums))
        .map(|page| page.id.value())
    else {
        unreachable!("the albums page is present");
    };
    runtime.update(|shell, _| {
        shell.open_album_filter(AlbumFilter::Genre("Folk".into()));
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let Some(new_page) = browser(&runtime)
        .and_then(|browser| browser.filtered.as_ref())
        .map(|page| page.id.value())
    else {
        unreachable!("the filtered page is present");
    };
    let old_area = CoverArea::owned(COVER_GRID, old_page);
    let new_area = CoverArea::owned(COVER_GRID, new_page);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(new_area)),
        "the new page keeps its covers"
    );
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(old_area)),
        "the old page releases its covers"
    );
}

#[test]
fn resizing_to_more_columns_requests_the_new_visible_covers() {
    let total = 10;
    let Some((mut runtime, executor, connector)) = manual_albums(FakeLibrary::with_albums(total))
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport((1280.0, 300.0), 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let initial = connector.library.cover_fetches();
    assert!(!initial.is_empty());
    assert!(initial.len() < total);
    runtime.set_viewport((2000.0, 300.0), 1.0);
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let resized = connector.library.cover_fetches();
    assert!(
        resized.len() > initial.len(),
        "the wider rows request covers of the new albums: {} -> {}",
        initial.len(),
        resized.len()
    );
}

#[test]
fn decades_are_scanned_only_when_the_album_list_revision_changes() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::with_albums(ALBUMS))
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "sidebar-years");
    settle(&mut runtime);
    let Some(scans) = browser(&runtime).map(Browser::decade_scans) else {
        unreachable!("the browser is open");
    };
    assert!(scans > 0);
    let renders = view_renders();
    runtime.update(|shell, tx| shell.show_view(LibraryView::Years, tx));
    settle(&mut runtime);
    assert!(view_renders() > renders, "the years page is drawn again");
    assert_eq!(
        browser(&runtime).map(Browser::decade_scans),
        Some(scans),
        "drawing the years page does not scan the albums again"
    );
    assert!(runtime.presented("2000s").is_none());
    for _ in 0..20 {
        connector.library.add_album();
    }
    press_f5(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(runtime.presented("2000s").is_some());
    assert!(
        browser(&runtime).is_some_and(|browser| browser.decade_scans() > scans),
        "a changed revision rebuilds the decades"
    );
}

#[test]
fn a_secondary_press_outside_the_sort_menu_closes_it() {
    let Some((mut runtime, _, _)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, SORT_BUTTON);
    assert!(runtime.presented(SORT_MENU).is_some());
    runtime.secondary_down(1100.0, 20.0);
    runtime.secondary_up(1100.0, 20.0);
    settle(&mut runtime);
    assert!(runtime.presented(SORT_MENU).is_none());
}

#[test]
fn the_sort_menu_does_not_steal_keys_from_the_album_menu() {
    let Some((mut runtime, _, _)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, SORT_BUTTON);
    let Some(([x, y, w, h], _)) = runtime.presented("album-0") else {
        unreachable!("the first album is visible");
    };
    runtime.secondary_down(x + w / 2.0, y + h / 2.0);
    runtime.secondary_up(x + w / 2.0, y + h / 2.0);
    settle(&mut runtime);
    assert!(runtime.presented(SORT_MENU).is_none());
    assert!(runtime.presented(MENU_KEY).is_some());
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    settle(&mut runtime);
    assert!(runtime.presented(MENU_KEY).is_none());
}

#[test]
fn navigating_away_closes_the_sort_menu() {
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(album) = AlbumId::try_from("album-0").ok() else {
        unreachable!("the fixture album id is valid");
    };
    let Some(artist) = ArtistId::try_from("artist-0").ok() else {
        unreachable!("the fixture artist id is valid");
    };
    let Some(playlist) = PlaylistId::try_from("playlist-0").ok() else {
        unreachable!("the fixture playlist id is valid");
    };
    let routes: [OpenRoute; 4] = [
        |shell, album, _, _, _| shell.open_album(album),
        |shell, _, artist, _, _| shell.open_artist(artist),
        |shell, _, _, playlist, tx| shell.open_playlist(playlist, tx),
        |shell, _, _, _, _| shell.open_album_filter(AlbumFilter::Genre("Folk".into())),
    ];
    for route in routes {
        click(&mut runtime, SORT_BUTTON);
        assert!(runtime.presented(SORT_MENU).is_some());
        let (album, artist, playlist) = (album.clone(), artist.clone(), playlist.clone());
        runtime.update(|shell, tx| route(shell, album, artist, playlist, tx));
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(runtime.presented(SORT_MENU).is_none());
        runtime.update(|shell, tx| {
            shell.show_view(LibraryView::Albums, tx);
            shell.close_details();
            shell.close_playlist();
        });
        pump(&mut runtime, &executor);
        settle(&mut runtime);
    }
}

#[test]
fn opening_a_session_closes_the_sort_menu() {
    let Some((mut runtime, executor, connector)) = open_albums(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, SORT_BUTTON);
    assert!(runtime.presented(SORT_MENU).is_some());
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let Some(session) = connector.resume(server).ok() else {
        unreachable!("the fixture session is available");
    };
    let page = runtime
        .state
        .screen_page()
        .unwrap_or(Page::Library(LibraryView::Albums));
    runtime.update(move |shell, _| {
        crate::shell::library::open_session(shell, session, page, SystemTime::now());
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(runtime.presented(SORT_MENU).is_none());
}

#[test]
fn browse_pages_keep_the_gpui_summaries_and_empty_states() {
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::with_albums(ALBUMS)) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "sidebar-years");
    settle(&mut runtime);
    assert!(has_text(&runtime, "4 decades"));
    assert!(has_text(&runtime, "10 albums"));
    click(&mut runtime, "sidebar-genres");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(has_text(&runtime, "3 genres"));
    assert!(has_text(&runtime, "14 albums"));
    let Some((mut runtime, executor, _)) = open_albums(FakeLibrary::without_genres()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, "sidebar-genres");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(has_text(&runtime, "This server has no genres."));
}
