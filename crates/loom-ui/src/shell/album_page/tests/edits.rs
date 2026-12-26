use loom_domain::{Favorite, Rating};

use super::super::header::{ALBUM_HEART_ID, album_star_id};
use super::super::menus::ALBUM_MORE_ID;
use super::super::tracks::{heart_id, track_more_id, track_star_id};
use super::{
    FIRST_ALBUM, album_favorite, album_rating, album_target, click_heart, favorite_of, page,
    rating_of, track_target,
};
use crate::fixtures::{FakeLibrary, STARRED_TRACK};
use crate::shell::annotation_sync::{SET_FAVORITE_TASK, SET_RATING_TASK};
use crate::shell::test_support::{click, open_album_page, pump, settle};
use rune::{Key, KeyEvent, Mods};

#[test]
fn starring_a_track_fills_its_heart_and_calls_the_server() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click_heart(&mut runtime, 0);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Starred));
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.favorite_changes(),
        track_target(0)
            .map(|target| (target, Favorite::Starred))
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Starred));
    assert!(
        connector.player.commands().is_empty(),
        "the heart does not play the track"
    );
}

#[test]
fn a_failed_star_rolls_the_heart_back() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::rejecting_favorites(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click_heart(&mut runtime, 0);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Starred));
    pump(&mut runtime, &executor);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Unstarred));
}

#[test]
fn starred_tracks_load_with_a_filled_heart_and_unstar_on_click() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    assert_eq!(
        favorite_of(&runtime, STARRED_TRACK),
        Some(Favorite::Starred)
    );
    click_heart(&mut runtime, STARRED_TRACK);
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.favorite_changes(),
        track_target(STARRED_TRACK)
            .map(|target| (target, Favorite::Unstarred))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_header_heart_stars_the_album() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, ALBUM_HEART_ID);
    assert_eq!(album_favorite(&runtime), Some(Favorite::Starred));
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.favorite_changes(),
        album_target()
            .map(|target| (target, Favorite::Starred))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn rating_a_track_four_stars_shows_it_and_calls_the_server() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_star_id(0, Rating::Four));
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Four));
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.rating_changes(),
        track_target(0)
            .map(|target| (target, Rating::Four))
            .into_iter()
            .collect::<Vec<_>>()
    );
    assert!(
        connector.player.commands().is_empty(),
        "rating does not play the track"
    );
}

#[test]
fn clicking_the_current_star_clears_the_rating() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_star_id(0, Rating::Two));
    click(&mut runtime, &track_star_id(0, Rating::Two));
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Unrated));
}

#[test]
fn a_failed_rating_rolls_the_stars_back() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::rejecting_favorites(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_star_id(0, Rating::Five));
    pump(&mut runtime, &executor);
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Unrated));
}

#[test]
fn the_header_stars_rate_the_album() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &album_star_id(Rating::Three));
    assert_eq!(album_rating(&runtime), Some(Rating::Three));
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.rating_changes(),
        album_target()
            .map(|target| (target, Rating::Three))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_rejected_favorite_leaves_the_page_and_the_menu_unstarred() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::rejecting_favorites(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, ALBUM_HEART_ID);
    assert_eq!(album_favorite(&runtime), Some(Favorite::Starred));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(album_favorite(&runtime), Some(Favorite::Unstarred));
    let Some(album) = page(&runtime).and_then(|page| page.loaded().map(|a| a.album.clone())) else {
        unreachable!("the album loaded");
    };
    assert_eq!(
        runtime
            .state
            .menu_favorite(&crate::shell::MenuTarget::Album(Box::new(album))),
        Favorite::Unstarred
    );

    click(&mut runtime, ALBUM_MORE_ID);
    settle(&mut runtime);
    let Some(target) = runtime.state.menu_target() else {
        unreachable!("the menu opens");
    };
    assert_eq!(runtime.state.menu_favorite(&target), Favorite::Unstarred);
    runtime.key(KeyEvent {
        key: Key::Escape,
        mods: Mods::default(),
    });
    runtime.frame(0.0);

    let Some(track) =
        page(&runtime).and_then(|page| page.loaded().and_then(|a| a.tracks.first().cloned()))
    else {
        unreachable!("the album loaded");
    };
    click(&mut runtime, &heart_id(0));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Unstarred));
    let target = crate::shell::MenuTarget::Track {
        track: Box::new(track),
        entry: None,
    };
    assert_eq!(runtime.state.menu_favorite(&target), Favorite::Unstarred);
    click(&mut runtime, &track_more_id(0));
    settle(&mut runtime);
    assert_eq!(runtime.state.menu_target(), Some(target));
    let Some(target) = runtime.state.menu_target() else {
        unreachable!("the menu opens");
    };
    assert_eq!(runtime.state.menu_favorite(&target), Favorite::Unstarred);
}

#[test]
fn a_rejected_rating_leaves_the_page_unrated() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::rejecting_favorites(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_star_id(0, Rating::Four));
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Four));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Unrated));

    click(&mut runtime, &album_star_id(Rating::Three));
    assert_eq!(album_rating(&runtime), Some(Rating::Three));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(album_rating(&runtime), Some(Rating::Unrated));
}

#[test]
fn two_quick_favorite_changes_keep_the_last_one() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    executor.hold(SET_FAVORITE_TASK);
    click_heart(&mut runtime, 0);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Starred));
    click_heart(&mut runtime, 0);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Unstarred));
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(favorite_of(&runtime, 0), Some(Favorite::Unstarred));
    let target = track_target(0);
    assert_eq!(
        connector.library.favorite_changes(),
        target.map_or_else(Vec::new, |target| vec![
            (target.clone(), Favorite::Starred),
            (target, Favorite::Unstarred)
        ])
    );
}

#[test]
fn two_quick_rating_changes_keep_the_last_one() {
    let Some((mut runtime, executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    executor.hold(SET_RATING_TASK);
    click(&mut runtime, &track_star_id(0, Rating::Four));
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Four));
    click(&mut runtime, &track_star_id(0, Rating::Two));
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Two));
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(rating_of(&runtime, 0), Some(Rating::Two));
    assert_eq!(
        connector.library.rating_changes(),
        track_target(0).map_or_else(Vec::new, |target| vec![
            (target.clone(), Rating::Four),
            (target, Rating::Two)
        ])
    );
}
