mod behavior;
mod look;
mod made_for_you;
mod sections;

use std::collections::HashSet;
use std::error::Error;

use jiff::ZonedDateTime;
use loom_domain::{
    AlbumId, AlbumSort, HomeShelf, PlaybackEvent, PlaybackState, ReleaseDate, Settings, ShuffleMode,
};
use loom_subsonic::AlbumListType;
use rune::Runtime;

use super::featured::FEATURED_ID;
use super::featured_card::{FEATURED_PLAY_ID, FEATURED_SHUFFLE_ID};
use super::made_for_you::CARD_PREFIX;
use super::on_this_day::TILE_PREFIX;
use super::recent::ROW_PREFIX;
use super::shelves::DiscoveryShelf;
use crate::MusicLibrary;
use crate::fixtures::{FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::library::Browser;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::screen::Page;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::title_bar::BREADCRUMB_CAPTION_ID;

const ROWS_PER_SHELF: usize = 3;
const YEARS_AGO: u16 = 5;

fn home_browser(runtime: &Runtime<Shell>) -> &Browser {
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the library browser is available");
    };
    browser
}

fn shelf_len(runtime: &Runtime<Shell>, kind: HomeShelf) -> Option<usize> {
    home_browser(runtime).home.shelves.get(&kind).map(Vec::len)
}

pub(super) fn shelf_album_ids(runtime: &Runtime<Shell>, kind: HomeShelf) -> Vec<AlbumId> {
    home_browser(runtime)
        .home
        .shelves
        .get(&kind)
        .into_iter()
        .flatten()
        .map(|album| album.id.clone())
        .collect()
}

pub(super) fn reveal_and_click(
    runtime: &mut Runtime<Shell>,
    executor: &crate::background::manual::ManualExecutor,
    key: &str,
) {
    runtime.update(|_, tx| tx.scroll_into_view(key.to_owned()));
    pump(runtime, executor);
    settle(runtime);
    click(runtime, key);
}

pub(super) fn last_play_queue(connector: &FakeConnector) -> Option<loom_domain::PlaybackQueue> {
    connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| {
            if let loom_audio::Command::Play(queue) = command {
                Some(queue)
            } else {
                None
            }
        })
}

#[test]
fn a_failing_shelf_does_not_hold_back_the_others() {
    let library = FakeLibrary::failing_lists(vec![AlbumListType::Frequent]);
    let (runtime, _, _) = require_fixture(open_library(library, Settings::default()));
    let lengths = HomeShelf::ALL.map(|kind| shelf_len(&runtime, kind));
    assert_eq!(
        lengths,
        [
            Some(ROWS_PER_SHELF),
            Some(ROWS_PER_SHELF),
            None,
            None,
            Some(ROWS_PER_SHELF),
            Some(ROWS_PER_SHELF),
        ]
    );
}

#[test]
fn starts_on_listen_now_with_its_shelves_and_the_date() {
    let (runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Home))
    );
    assert_eq!(
        shelf_len(&runtime, HomeShelf::RecentlyAdded),
        Some(ROWS_PER_SHELF)
    );
    assert!(runtime.presented(BREADCRUMB_CAPTION_ID).is_some());
    assert!(home_browser(&runtime).home_caption.is_some());
}

#[test]
fn clicking_a_recently_played_album_opens_it() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let expected = shelf_album_ids(&runtime, HomeShelf::RecentlyPlayed);
    let Some(first) = expected.first().cloned() else {
        unreachable!("recently played shelf is loaded");
    };
    let key = format!("{ROW_PREFIX}-0");
    reveal_and_click(&mut runtime, &executor, &key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let opened = home_browser(&runtime)
        .album
        .as_ref()
        .map(|page| page.album.clone());
    assert_eq!(opened, Some(first));
}

#[test]
fn features_a_favorite_and_plays_it_from_the_hero() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let featured_id = home_browser(&runtime)
        .home
        .featured
        .as_ref()
        .map(|album| album.id.clone());
    let Some(featured_id) = featured_id else {
        unreachable!("featured album is chosen");
    };
    click(&mut runtime, FEATURED_PLAY_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let queue = require_fixture(last_play_queue(&connector));
    assert_eq!(
        queue.current().and_then(|track| track.album_id.as_ref()),
        Some(&featured_id)
    );
}

#[test]
fn shuffling_the_featured_album_enables_shuffle_on_the_queue() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    click(&mut runtime, FEATURED_SHUFFLE_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let queue = require_fixture(last_play_queue(&connector));
    assert_eq!(queue.shuffle_mode(), ShuffleMode::On);
    assert_eq!(
        queue.current().and_then(|track| track.album_id.as_ref()),
        home_browser(&runtime)
            .home
            .featured
            .as_ref()
            .map(|album| &album.id)
    );
}

#[test]
fn clicking_the_featured_cover_opens_its_album() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let featured_id = home_browser(&runtime)
        .home
        .featured
        .as_ref()
        .map(|album| album.id.clone());
    click(&mut runtime, &format!("{FEATURED_ID}-0"));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        home_browser(&runtime)
            .album
            .as_ref()
            .map(|page| page.album.clone()),
        featured_id
    );
}

#[test]
fn hides_rediscover_when_the_server_has_no_starred_or_rated_albums() {
    let library = FakeLibrary::failing_lists(vec![AlbumListType::Starred]);
    let (runtime, _, _) = require_fixture(open_library(library, Settings::default()));
    assert!(runtime.presented("home-rediscover-0").is_none());
    assert!(
        runtime
            .presented(DiscoveryShelf::Rediscover.see_all_id())
            .is_none()
    );
    assert!(runtime.presented("home-random-picks-0").is_some());
}

#[test]
fn clicking_a_tile_on_any_shelf_opens_its_album() {
    const ALBUM_PLAY_BUTTON: &str = "album-play";
    for shelf in DiscoveryShelf::ALL {
        let (mut runtime, executor, _) =
            require_fixture(open_library(FakeLibrary::default(), Settings::default()));
        let expected = if let Some(source) = shelf.source() {
            shelf_album_ids(&runtime, source).into_iter().next()
        } else {
            let home = &home_browser(&runtime).home;
            home.rediscover.first().map(|album| album.id.clone())
        };
        let Some(expected) = expected else {
            unreachable!("shelf has an album in the default fixture");
        };
        let key = format!("{}-0", shelf.tile_prefix());
        reveal_and_click(&mut runtime, &executor, &key);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert_eq!(
            home_browser(&runtime)
                .album
                .as_ref()
                .map(|page| page.album.clone()),
            Some(expected),
            "{}",
            shelf.heading()
        );
        assert!(
            runtime.presented(ALBUM_PLAY_BUTTON).is_some(),
            "{} opens the album page",
            shelf.heading()
        );
    }
}

#[test]
fn featured_and_recent_clicks_open_the_album_page() {
    const ALBUM_PLAY_BUTTON: &str = "album-play";
    for key in [format!("{FEATURED_ID}-0"), format!("{ROW_PREFIX}-0")] {
        let (mut runtime, executor, _) =
            require_fixture(open_library(FakeLibrary::default(), Settings::default()));
        reveal_and_click(&mut runtime, &executor, &key);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(
            home_browser(&runtime).album.is_some()
                && runtime.presented(ALBUM_PLAY_BUTTON).is_some(),
            "{key} opens the album page"
        );
    }
}

#[test]
fn see_all_opens_the_album_grid_in_the_shelf_order() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    reveal_and_click(
        &mut runtime,
        &executor,
        DiscoveryShelf::MostPlayed.see_all_id(),
    );
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Albums))
    );
    assert_eq!(runtime.state.settings.album_sort, AlbumSort::MostPlayed);
    let list = home_browser(&runtime)
        .view_page(LibraryView::Albums)
        .and_then(|page| page.albums.as_ref())
        .map(|list| list.list.clone());
    assert_eq!(list, Some(AlbumListType::from(AlbumSort::MostPlayed)));
}

#[test]
fn see_all_on_rediscover_opens_favorites() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    reveal_and_click(
        &mut runtime,
        &executor,
        DiscoveryShelf::Rediscover.see_all_id(),
    );
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.state.screen_page(),
        Some(Page::Library(LibraryView::Favorites))
    );
    assert!(runtime.presented("favorites-page").is_some());
    assert!(runtime.presented("title-content").is_none());
}

#[test]
fn shows_albums_released_on_this_day_in_an_earlier_year() -> Result<(), Box<dyn Error>> {
    let now = ZonedDateTime::now();
    let year = u16::try_from(now.year())? - YEARS_AGO;
    let release = ReleaseDate::new(
        year,
        Some(u8::try_from(now.month())?),
        Some(u8::try_from(now.day())?),
    )?;
    let library = FakeLibrary::first_album_released(release);
    let (runtime, _, _) = require_fixture(open_library(library, Settings::default()));
    let names: Vec<&str> = home_browser(&runtime)
        .home
        .on_this_day
        .iter()
        .map(|item| item.album.name.as_str())
        .collect();
    assert_eq!(names, vec![FIRST_ALBUM_TITLE]);
    assert!(runtime.presented(&format!("{TILE_PREFIX}-0")).is_some());
    Ok(())
}

#[test]
fn a_mix_card_plays_songs_from_more_than_one_artist() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let key = format!("{CARD_PREFIX}-0");
    reveal_and_click(&mut runtime, &executor, &key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let queue = require_fixture(last_play_queue(&connector));
    let artists: HashSet<String> = queue
        .current()
        .into_iter()
        .chain(queue.upcoming())
        .filter_map(|track| track.artists.display.clone())
        .collect();
    assert!(artists.len() > 1, "mix spans multiple artists: {artists:?}");
}

#[test]
fn hides_mix_cards_when_the_server_finds_no_similar_songs() {
    let (runtime, _, _) = require_fixture(open_library(
        FakeLibrary::without_last_fm(),
        Settings::default(),
    ));
    assert!(runtime.presented(&format!("{CARD_PREFIX}-0")).is_none());
    assert!(runtime.presented("home-recently-added-0").is_some());
}

#[test]
fn right_clicking_a_shelf_tile_opens_its_album_menu_without_opening_it() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let key = "home-recently-added-0";
    runtime.update(|_, tx| tx.scroll_into_view(key.to_owned()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    secondary_click(&mut runtime, key);
    assert!(runtime.state.action_menu.is_some());
    assert!(home_browser(&runtime).album.is_none());
}

pub(super) fn secondary_click(runtime: &mut Runtime<Shell>, key: &str) {
    runtime.update(|_, tx| tx.scroll_into_view(key.to_owned()));
    settle(runtime);
    let ([x, y, w, h], _) = require_fixture(runtime.presented(key));
    runtime.secondary_down(x + w * 0.5, y + h * 0.5);
    runtime.secondary_up(x + w * 0.5, y + h * 0.5);
    settle(runtime);
}

#[test]
fn unchanged_mix_sources_are_not_started_twice() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    runtime.update(|shell, _| {
        let Some(browser) = shell.browser_mut() else {
            unreachable!("the test setup is available");
        };
        let home = &mut browser.home;
        assert!(!home.mixes.is_empty());
        let sources = home.mix_sources.clone();
        assert_ne!(sources.len(), 0);
        assert!(
            !home.start_mixes(sources.clone()),
            "unchanged mix sources must not start another mix load"
        );
        assert!(
            !home.mixes.is_empty(),
            "skipping an unchanged mix load keeps the loaded mixes"
        );
        let Some(first) = sources.first().cloned() else {
            unreachable!("the test setup is available");
        };
        let mut changed = sources;
        changed.push(first);
        assert!(home.start_mixes(changed), "new mix sources start a load");
        assert!(home.mixes.is_empty());
    });
}

#[test]
fn home_album_tiles_do_not_show_playing_marks_or_toggles() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let featured = home_browser(&runtime)
        .home
        .featured
        .as_ref()
        .map(|album| album.id.clone());
    let Some(featured) = featured else {
        unreachable!("featured album is chosen");
    };
    let tracks = require_fixture(connector.library.album(&featured).ok()).tracks;
    let Some(first) = tracks.first().cloned() else {
        unreachable!("the featured album has tracks");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    for event in [
        PlaybackEvent::TrackStarted(first.id),
        PlaybackEvent::StateChanged(PlaybackState::Playing),
    ] {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.find("album-card-toggle").is_none(),
        "home album tiles have no toggle"
    );
    assert!(
        runtime.find("playing-mark").is_none(),
        "home album tiles and rows show no playing mark"
    );
}
