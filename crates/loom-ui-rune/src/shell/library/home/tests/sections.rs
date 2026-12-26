use std::error::Error;

use jiff::ZonedDateTime;
use loom_domain::{AlbumId, HomeShelf, ReleaseDate, Settings};
use loom_subsonic::AlbumListType;

use super::super::render::{
    GREETING_SECTION_KEY, MADE_FOR_YOU_SECTION_KEY, ON_THIS_DAY_SECTION_KEY, RECENT_SECTION_KEY,
    shelf_section_key,
};
use super::super::row_arrows::Direction;
use super::super::shelves::{DiscoveryShelf, HomeRow};
use super::{
    ROW_PREFIX, TILE_PREFIX, YEARS_AGO, home_browser, pump, reveal_and_click, secondary_click,
    settle,
};
use crate::fixtures::FakeLibrary;
use crate::shell::test_support::{open_library, require_fixture};

#[test]
fn right_clicking_recent_or_mix_does_not_open_the_album_menu() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    for key in [format!("{ROW_PREFIX}-0"), "home-mix-0".to_owned()] {
        secondary_click(&mut runtime, key.as_str());
        assert!(home_browser(&runtime).album.is_none());
        assert!(runtime.state.action_menu.is_none());
    }
}

#[test]
fn shows_see_all_only_where_gpui_shows_it() {
    let (runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    for shelf in [
        DiscoveryShelf::RecentlyAdded,
        DiscoveryShelf::MostPlayed,
        DiscoveryShelf::Rediscover,
    ] {
        assert!(
            runtime.presented(shelf.see_all_id()).is_some(),
            "{}",
            shelf.heading()
        );
    }
    assert!(
        runtime
            .presented(DiscoveryShelf::RandomPicks.see_all_id())
            .is_none()
    );
    assert!(
        runtime
            .presented(&Direction::Next.key(HomeRow::Shelf(DiscoveryShelf::RecentlyAdded)))
            .is_some()
    );
}

#[test]
fn missing_sections_render_nothing_and_empty_home_still_shows_greeting() {
    let failing = FakeLibrary::failing_lists(
        HomeShelf::ALL
            .into_iter()
            .map(AlbumListType::from)
            .collect::<Vec<_>>()
            .into_iter()
            .chain([AlbumListType::AlphabeticalByName])
            .collect(),
    );
    let (runtime, _, _) = require_fixture(open_library(failing, Settings::default()));
    for key in [
        RECENT_SECTION_KEY.to_owned(),
        MADE_FOR_YOU_SECTION_KEY.to_owned(),
        ON_THIS_DAY_SECTION_KEY.to_owned(),
        shelf_section_key(DiscoveryShelf::RecentlyAdded),
        shelf_section_key(DiscoveryShelf::MostPlayed),
        shelf_section_key(DiscoveryShelf::Rediscover),
        shelf_section_key(DiscoveryShelf::RandomPicks),
    ] {
        assert!(runtime.presented(&key).is_none(), "{key} is absent");
    }
    assert!(runtime.presented(GREETING_SECTION_KEY).is_some());
}

#[test]
fn on_this_day_tiles_open_albums_and_offer_the_album_menu() -> Result<(), Box<dyn Error>> {
    let today = ZonedDateTime::now();
    let year = u16::try_from(today.year())?.saturating_sub(YEARS_AGO);
    let release = ReleaseDate::new(
        year,
        Some(u8::try_from(today.month())?),
        Some(u8::try_from(today.day())?),
    )?;

    let (mut click_rt, click_ex, _) = require_fixture(open_library(
        FakeLibrary::first_album_released(release),
        Settings::default(),
    ));
    let key = format!("{TILE_PREFIX}-0");
    reveal_and_click(&mut click_rt, &click_ex, &key);
    pump(&mut click_rt, &click_ex);
    settle(&mut click_rt);
    assert_eq!(
        home_browser(&click_rt)
            .album
            .as_ref()
            .map(|page| page.album.clone()),
        Some(AlbumId::try_from("album-0")?),
    );

    let (mut menu_rt, _menu_ex, _) = require_fixture(open_library(
        FakeLibrary::first_album_released(release),
        Settings::default(),
    ));
    secondary_click(&mut menu_rt, &key);
    assert!(menu_rt.state.action_menu.is_some());
    assert!(home_browser(&menu_rt).album.is_none());
    Ok(())
}
