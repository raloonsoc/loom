use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext, ElementId, Entity, ScrollDelta, TestAppContext, point, px,
};

const VISIBLE_TOP: f32 = 200.0;
const YEARS_AGO: i16 = 5;
const CAROUSEL_ALBUMS: usize = 12;
const HORIZONTAL_SCROLL: f32 = 240.0;
const VERTICAL_SCROLL: f32 = 180.0;
use loom_audio::Command;
use loom_domain::{AlbumSort, HomeShelf, ReleaseDate};
use loom_subsonic::AlbumListType;

use super::HomePage;
use super::shelves::{DiscoveryShelf, HomeRow};
use crate::app_shell::library::LibraryContent;
use crate::app_shell::page_transition::PAGE_ENTRANCE;
use crate::app_shell::player_bar::tests::start_first_track_from;
use crate::app_shell::player_bar::{COLLAPSE_ID, EXPAND_ID, SHEET_SLIDE};
use crate::app_shell::sidebar::LibraryView;
use crate::app_shell::test_support::{
    FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary, MemorySettings, click, open_shell,
    open_shell_with, saved_server, top_of,
};
use crate::app_shell::{AppShell, Page, Screen};
use crate::settings_store::SettingsStore;
use loom_domain::Settings;

mod row_arrows;

#[test]
fn every_listen_now_row_keeps_its_own_scroll_position() {
    const SCROLLED: f32 = -120.0;
    let scrolls = super::RowScrolls::new();
    let rows: Vec<HomeRow> = HomeRow::all().collect();
    assert_eq!(rows.len(), HomeRow::COUNT, "every row is listed once");

    for row in &rows {
        scrolls.get(*row).set_offset(point(px(SCROLLED), px(0.0)));
        for other in rows.iter().filter(|other| *other != row) {
            assert_eq!(
                scrolls.get(*other).offset().x,
                px(0.0),
                "scrolling {row:?} moved {other:?}"
            );
        }
        scrolls.get(*row).set_offset(point(px(0.0), px(0.0)));
    }
}

fn home_page(cx: &TestAppContext, shell: &Entity<AppShell>) -> Option<Entity<HomePage>> {
    cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => Some(browser.home.clone()),
        Screen::Library { .. } | Screen::Connect(_) => None,
    })
}

#[gpui::test]
fn a_failing_shelf_does_not_hold_back_the_others(cx: &mut TestAppContext) {
    let library = FakeLibrary::failing_lists(vec![AlbumListType::Frequent]);
    let connector = Arc::new(FakeConnector::with_library(library));
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, connector, Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();
    assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

    let loaded = home_page(cx, &shell).map(|home| {
        cx.read(|cx| {
            let home = home.read(cx);
            HomeShelf::ALL.map(|shelf| home.shelf(shelf).map(<[_]>::len))
        })
    });

    assert_eq!(
        loaded,
        Some([Some(3), Some(3), None, None, Some(3), Some(3)]),
        "every shelf but the failing most played and the unrated highest is delivered"
    );
}

#[gpui::test]
fn starts_on_listen_now_with_its_shelves_and_the_date(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = saved_server().ok().and_then(|server| {
        settings.save(&Settings::default()).ok()?;
        open_shell_with(cx, Arc::default(), &settings, Some(server)).ok()
    });
    assert!(opened.is_some(), "the library opens");
    let Some((_window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();

    let recently_added = home_page(cx, &shell).and_then(|home| {
        cx.read(|cx| {
            home.read(cx)
                .shelf(HomeShelf::RecentlyAdded)
                .map(<[_]>::len)
        })
    });
    let breadcrumb = cx.update(|cx| shell.update(cx, |shell, cx| shell.breadcrumb(cx)));

    assert_eq!(recently_added, Some(3), "the start page loads its shelves");
    assert_eq!(breadcrumb.as_ref().map(|crumb| crumb.root), Some("Home"));
    assert!(
        breadcrumb.and_then(|crumb| crumb.caption).is_some(),
        "the header shows today's date"
    );
}

#[gpui::test]
fn clicking_a_recently_played_album_opens_it(cx: &mut TestAppContext) {
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, Arc::default(), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();
    assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

    assert!(click(cx, window, (super::recent::ROW_PREFIX, 0_usize)).is_some());

    let album = cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => browser
            .album
            .as_ref()
            .and_then(|(page, _)| page.read(cx).title()),
        Screen::Library { .. } | Screen::Connect(_) => None,
    });
    assert_eq!(album, Some(FIRST_ALBUM_TITLE.into()));
}

#[gpui::test]
fn features_a_favorite_and_plays_it_from_the_hero(cx: &mut TestAppContext) {
    let connector = Arc::new(FakeConnector::default());
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, Arc::clone(&connector), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();
    assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

    let featured = home_page(cx, &shell)
        .and_then(|home| cx.read(|cx| home.read(cx).featured().map(|album| album.id.clone())));
    assert!(featured.is_some(), "an album is featured");
    assert!(click(cx, window, super::featured::FEATURED_PLAY_ID).is_some());

    let played = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => queue.current().and_then(|track| track.album_id.clone()),
            _ => None,
        });
    assert_eq!(played, featured, "Play starts the featured album");
}

fn open_home(
    cx: &mut TestAppContext,
    library: FakeLibrary,
) -> Option<(AnyWindowHandle, Entity<AppShell>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let server = saved_server().ok()?;
    let (window, shell) = open_shell(cx, connector, Some(server)).ok()?;
    cx.run_until_parked();
    click(cx, window, LibraryView::Home.entry_id())?;
    Some((window, shell))
}

fn shows(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) -> bool {
    let id = id.into();
    cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        window.try_find(id).is_some()
    })
    .unwrap_or(false)
}

fn scroll_into_view(cx: &mut TestAppContext, window: AnyWindowHandle, id: impl Into<ElementId>) {
    let id = id.into();
    let scrolled = cx.update_window(window, |_, window, cx| {
        window.render_frame(cx);
        let top = window.find(id).bounds().top();
        let delta = point(px(0.0), px(VISIBLE_TOP) - top);
        window.scroll(super::PAGE_ID, ScrollDelta::Pixels(delta), cx);
    });
    assert!(scrolled.is_ok(), "the window is open");
}

#[gpui::test]
fn hides_rediscover_when_the_server_has_no_starred_or_rated_albums(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::failing_lists(vec![AlbumListType::Starred]));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, _shell)) = opened else {
        return;
    };

    let rediscover = DiscoveryShelf::Rediscover;
    assert!(!shows(cx, window, (rediscover.tile_prefix(), 0_usize)));
    assert!(!shows(cx, window, rediscover.see_all_id()));
    assert!(shows(
        cx,
        window,
        (DiscoveryShelf::RandomPicks.tile_prefix(), 0_usize)
    ));
}

#[gpui::test]
fn clicking_a_tile_on_any_shelf_opens_its_album(cx: &mut TestAppContext) {
    for shelf in DiscoveryShelf::ALL {
        let opened = open_home(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the home page opens");
        let Some((window, shell)) = opened else {
            return;
        };

        let tile = (shelf.tile_prefix(), 0_usize);
        scroll_into_view(cx, window, tile);
        assert!(click(cx, window, tile).is_some(), "{shelf:?} shows a tile");

        let opened_album = cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.album.is_some(),
            Screen::Library { .. } | Screen::Connect(_) => false,
        });
        assert!(opened_album, "a tile on {shelf:?} opens its album");
    }
}

#[gpui::test]
fn see_all_opens_the_album_grid_in_the_shelf_order(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };

    scroll_into_view(cx, window, DiscoveryShelf::MostPlayed.see_all_id());
    assert!(click(cx, window, DiscoveryShelf::MostPlayed.see_all_id()).is_some());

    let shown = cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            page,
            content: LibraryContent::Ready(browser),
            ..
        } => Some((*page, browser.grid.read(cx).shown_sort())),
        Screen::Library { .. } | Screen::Connect(_) => None,
    });
    assert_eq!(
        shown,
        Some((Page::Library(LibraryView::Albums), AlbumSort::MostPlayed))
    );
}

#[gpui::test]
fn shows_albums_released_on_this_day_in_an_earlier_year(cx: &mut TestAppContext) {
    let today = jiff::ZonedDateTime::now().date();
    let release = u16::try_from(today.year() - YEARS_AGO)
        .ok()
        .and_then(|year| {
            let month = u8::try_from(today.month()).ok()?;
            let day = u8::try_from(today.day()).ok()?;
            ReleaseDate::new(year, Some(month), Some(day)).ok()
        });
    assert!(release.is_some(), "today has a valid release date");
    let Some(release) = release else {
        return;
    };
    let opened = open_home(cx, FakeLibrary::first_album_released(release));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };

    let anniversaries = home_page(cx, &shell).map(|home| {
        cx.read(|cx| {
            home.read(cx)
                .on_this_day()
                .map(|album| album.name.clone())
                .collect::<Vec<_>>()
        })
    });

    assert_eq!(anniversaries, Some(vec![FIRST_ALBUM_TITLE.to_owned()]));
    assert!(shows(
        cx,
        window,
        (super::on_this_day::TILE_PREFIX, 0_usize)
    ));
}

#[gpui::test]
fn a_mix_card_plays_songs_from_more_than_one_artist(cx: &mut TestAppContext) {
    let connector = Arc::new(FakeConnector::default());
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, Arc::clone(&connector), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, _shell)) = opened else {
        return;
    };
    cx.run_until_parked();
    assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

    assert!(click(cx, window, (super::made_for_you::CARD_PREFIX, 0_usize)).is_some());

    let artists = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(
                queue
                    .current()
                    .into_iter()
                    .chain(queue.upcoming())
                    .filter_map(|track| track.artists.display.clone())
                    .collect::<std::collections::HashSet<_>>(),
            ),
            _ => None,
        });
    assert!(
        artists.is_some_and(|artists| artists.len() > 1),
        "the mix plays songs by several artists"
    );
}

#[gpui::test]
fn hides_mix_cards_when_the_server_finds_no_similar_songs(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::without_last_fm());
    assert!(opened.is_some(), "the home page opens");
    let Some((window, _shell)) = opened else {
        return;
    };

    assert!(!shows(
        cx,
        window,
        (super::made_for_you::CARD_PREFIX, 0_usize)
    ));
    assert!(shows(
        cx,
        window,
        (DiscoveryShelf::RecentlyAdded.tile_prefix(), 0_usize)
    ));
}

fn wait(cx: &mut TestAppContext, time: std::time::Duration) {
    cx.executor().advance_clock(time);
    cx.run_until_parked();
}

#[gpui::test]
fn home_keeps_its_scroll_position_while_now_playing_is_open(cx: &mut TestAppContext) {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
    let playing = start_first_track_from(cx, connector);
    assert!(playing.is_some(), "a track plays");
    let Some((opened, _bar)) = playing else {
        return;
    };
    let window = opened.window;
    assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());
    wait(cx, PAGE_ENTRANCE);
    let tile = (DiscoveryShelf::RandomPicks.tile_prefix(), 0_usize);
    let resting = top_of(cx, window, tile);
    scroll_into_view(cx, window, tile);
    let scrolled = top_of(cx, window, tile);
    assert_ne!(scrolled, resting, "the page scrolls");

    assert!(click(cx, window, EXPAND_ID).is_some());
    wait(cx, SHEET_SLIDE);
    assert!(click(cx, window, COLLAPSE_ID).is_some());
    wait(cx, SHEET_SLIDE.max(PAGE_ENTRANCE));

    assert_eq!(top_of(cx, window, tile), scrolled);
}

#[gpui::test]
fn a_carousel_keeps_its_horizontal_offset_after_a_rerender(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::with_albums(CAROUSEL_ALBUMS));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };
    let Some(home) = home_page(cx, &shell) else {
        return;
    };

    let row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let tile = (DiscoveryShelf::RecentlyAdded.tile_prefix(), 0_usize);
    scroll_into_view(cx, window, tile);
    let page_before = cx.read(|cx| home.read(cx).scroll.offset().y);

    let scrolled = cx.update_window(window, |_, window, cx| {
        window.scroll(
            tile,
            ScrollDelta::Pixels(point(px(-HORIZONTAL_SCROLL), px(0.0))),
            cx,
        );
    });
    assert!(scrolled.is_ok(), "the window is open");

    let offset = cx.read(|cx| home.read(cx).row_scrolls.get(row).offset());
    assert_eq!(offset.x, px(-HORIZONTAL_SCROLL), "the carousel scrolls");
    assert_eq!(offset.y, px(0.0), "the carousel only scrolls sideways");
    assert_eq!(
        cx.read(|cx| home.read(cx).scroll.offset().y),
        page_before,
        "scrolling a carousel sideways leaves the page alone"
    );

    home.update(cx, |_, cx| cx.notify());
    let rendered = cx.update_window(window, |_, window, cx| window.render_frame(cx));
    assert!(rendered.is_ok(), "the window is open");

    assert_eq!(
        cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x),
        px(-HORIZONTAL_SCROLL),
        "the carousel keeps its offset while the page re-renders"
    );
}

#[gpui::test]
fn scrolling_vertically_over_a_carousel_scrolls_the_page(cx: &mut TestAppContext) {
    let opened = open_home(cx, FakeLibrary::with_albums(CAROUSEL_ALBUMS));
    assert!(opened.is_some(), "the home page opens");
    let Some((window, shell)) = opened else {
        return;
    };
    let Some(home) = home_page(cx, &shell) else {
        return;
    };

    let row = HomeRow::Shelf(DiscoveryShelf::MostPlayed);
    let tile = (DiscoveryShelf::MostPlayed.tile_prefix(), 0_usize);
    scroll_into_view(cx, window, tile);
    let page_before = cx.read(|cx| home.read(cx).scroll.offset().y);
    let row_before = cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x);

    let scrolled = cx.update_window(window, |_, window, cx| {
        window.scroll(
            tile,
            ScrollDelta::Pixels(point(px(0.0), px(-VERTICAL_SCROLL))),
            cx,
        );
    });
    assert!(scrolled.is_ok(), "the window is open");

    assert!(
        cx.read(|cx| home.read(cx).scroll.offset().y) < page_before,
        "a vertical wheel over a carousel scrolls the page"
    );
    assert_eq!(
        cx.read(|cx| home.read(cx).row_scrolls.get(row).offset().x),
        row_before,
        "a vertical wheel over a carousel does not scroll it sideways"
    );
}
