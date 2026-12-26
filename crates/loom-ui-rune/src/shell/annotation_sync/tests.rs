use loom_domain::{AlbumId, Favorite, Rating, TrackId};
use loom_subsonic::StarTarget;

use super::{FAVORITE_FAILED, RATING_FAILED, SET_FAVORITE_TASK, SET_RATING_TASK};
use crate::fixtures::FakeLibrary;
use crate::shell::MenuTarget;
use crate::shell::test_support::{albums_settings, open_library};

fn track_target(index: usize) -> StarTarget {
    TrackId::try_from(format!("album-0-track-{index}")).map_or_else(
        |_| unreachable!("the fixture track is valid"),
        StarTarget::Track,
    )
}

fn album_target() -> StarTarget {
    AlbumId::try_from("album-0").map_or_else(
        |_| unreachable!("the fixture album is valid"),
        StarTarget::Album,
    )
}

#[test]
fn the_rejection_of_the_last_quick_favorite_returns_to_the_confirmed_one() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the browser is open");
    };
    let target = track_target(0);
    executor.hold(SET_FAVORITE_TASK);
    runtime.update(|shell, _| {
        shell.toggle_favorite(owner, target.clone(), Favorite::Unstarred);
        shell.toggle_favorite(owner, target.clone(), Favorite::Unstarred);
        shell.finish_favorite(owner, target.clone(), Favorite::Starred, true);
        assert_eq!(
            shell.favorite_for(&target, Favorite::Unstarred),
            Favorite::Unstarred
        );
        shell.finish_favorite(owner, target.clone(), Favorite::Unstarred, false);
        assert_eq!(
            shell.favorite_for(&target, Favorite::Unstarred),
            Favorite::Starred
        );
        assert_eq!(
            shell.notice.as_ref().map(|notice| notice.message.as_str()),
            Some(FAVORITE_FAILED)
        );
    });
    let track = crate::fixtures::FakeLibrary::tracks(
        &AlbumId::try_from("album-0").unwrap_or_else(|_| unreachable!("valid album id")),
    )
    .ok()
    .and_then(|tracks| tracks.first().cloned())
    .unwrap_or_else(|| unreachable!("the fixture track exists"));
    assert_eq!(
        runtime.state.menu_favorite(&MenuTarget::track(track)),
        Favorite::Starred
    );
}

#[test]
fn the_rejection_of_the_last_quick_rating_returns_to_the_confirmed_one() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the browser is open");
    };
    let target = album_target();
    executor.hold(SET_RATING_TASK);
    runtime.update(|shell, _| {
        shell.set_rating(owner, target.clone(), Rating::Unrated, Rating::Four);
        shell.set_rating(owner, target.clone(), Rating::Unrated, Rating::Two);
        shell.finish_rating(owner, target.clone(), Rating::Four, true);
        let rating = |shell: &crate::shell::Shell| {
            shell
                .browser()
                .map(|browser| browser.annotations.rating_for(&target, Rating::Unrated))
        };
        assert_eq!(rating(shell), Some(Rating::Two));
        shell.finish_rating(owner, target.clone(), Rating::Two, false);
        assert_eq!(rating(shell), Some(Rating::Four));
        assert_eq!(
            shell.notice.as_ref().map(|notice| notice.message.as_str()),
            Some(RATING_FAILED)
        );
    });
}

#[test]
fn a_later_reload_value_replaces_an_accepted_change() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let Some(owner) = runtime.state.browser().map(|browser| browser.id) else {
        unreachable!("the browser is open");
    };
    let favorite = track_target(0);
    let rating = track_target(0);
    runtime.update(|shell, _| {
        shell.toggle_favorite(owner, favorite.clone(), Favorite::Unstarred);
        shell.set_rating(owner, rating.clone(), Rating::Unrated, Rating::Four);
    });
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.favorite_for(&favorite, Favorite::Unstarred),
        Favorite::Starred
    );
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the browser is open");
    };
    assert_eq!(
        browser.annotations.rating_for(&rating, Rating::Unrated),
        Rating::Four
    );
    runtime.update(|shell, _| {
        let Some(browser) = shell.browser_mut() else {
            unreachable!("the browser is open");
        };
        browser
            .annotations
            .reconcile_favorite(&favorite, Favorite::Unstarred);
        browser.annotations.reconcile_rating(&rating, Rating::Two);
        assert_eq!(
            browser
                .annotations
                .favorite_for(&favorite, Favorite::Unstarred),
            Favorite::Unstarred
        );
        assert_eq!(
            browser.annotations.rating_for(&rating, Rating::Unrated),
            Rating::Two
        );
    });
}
