use super::super::artist_links::artist_link_id;
use super::super::header::{ARTIST_AVATAR_ID, ARTIST_LINK_ID, EXPLICIT_BADGE_ID, PLAY_ID};
use super::super::tracks::{CLOCK_HEADER_ID, disc_title_id, duration_id, track_id};
use super::{FIRST_ALBUM, open_index, texts, top};
use crate::fixtures::{
    ALBUM_WITH_ARTIST_ART, ALBUM_WITH_MISSING_ARTIST, ALBUM_WITHOUT_ARTIST_ART, FakeLibrary,
    REISSUE_LABEL, REISSUE_ORIGINAL_YEAR,
};
use crate::shell::test_support::{click, open_album_page, settle};

#[test]
fn the_artist_avatar_shows_when_the_artist_has_art() {
    let Some((runtime, _executor, _connector)) =
        open_index(FakeLibrary::default(), ALBUM_WITH_ARTIST_ART)
    else {
        unreachable!("the test setup is available");
    };
    assert!(runtime.presented(ARTIST_AVATAR_ID).is_some());
}

#[test]
fn no_avatar_when_the_artist_has_no_art() {
    let Some((runtime, _executor, _connector)) =
        open_index(FakeLibrary::default(), ALBUM_WITHOUT_ARTIST_ART)
    else {
        unreachable!("the test setup is available");
    };
    assert!(runtime.presented(PLAY_ID).is_some(), "the album loaded");
    assert!(runtime.presented(ARTIST_AVATAR_ID).is_none());
}

#[test]
fn a_failing_artist_lookup_still_loads_the_album_without_an_avatar() {
    let Some((runtime, _executor, _connector)) =
        open_index(FakeLibrary::default(), ALBUM_WITH_MISSING_ARTIST)
    else {
        unreachable!("the test setup is available");
    };
    assert!(runtime.presented(PLAY_ID).is_some(), "the album loaded");
    assert!(runtime.presented(ARTIST_AVATAR_ID).is_none());
}

#[test]
fn a_multi_disc_album_shows_each_disc_title_above_its_tracks() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::with_reissues(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let first_disc = top(&runtime, &disc_title_id(1));
    let second_disc = top(&runtime, &disc_title_id(2));
    let last_of_first = top(&runtime, &track_id(2));
    let first_of_second = top(&runtime, &track_id(3));
    let first_track = top(&runtime, &track_id(0));
    assert!(
        first_disc
            .zip(first_track)
            .is_some_and(|(disc, track)| disc < track)
    );
    assert!(
        second_disc
            .zip(last_of_first)
            .is_some_and(|(disc, track)| disc > track)
    );
    assert!(
        second_disc
            .zip(first_of_second)
            .is_some_and(|(disc, track)| disc < track)
    );
}

#[test]
fn a_reissue_shows_its_original_year_release_type_label_and_explicit_badge() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::with_reissues(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some((eyebrow, details)) = texts(&runtime) else {
        unreachable!("the album loaded");
    };
    assert_eq!(eyebrow, "ALBUM · COMPILATION");
    assert!(details.contains(&format!("Originally released {REISSUE_ORIGINAL_YEAR}")));
    assert!(details.contains(REISSUE_LABEL));
    assert!(runtime.presented(EXPLICIT_BADGE_ID).is_some());
}

#[test]
fn an_album_without_extended_metadata_shows_no_empty_headers() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some((eyebrow, details)) = texts(&runtime) else {
        unreachable!("the album loaded");
    };
    assert_eq!(eyebrow, "ALBUM");
    assert!(!details.contains("Originally"));
    assert_eq!(top(&runtime, &disc_title_id(1)), None);
    assert!(runtime.presented(EXPLICIT_BADGE_ID).is_none());
}

#[test]
fn the_clock_header_aligns_with_the_track_durations() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let clock = runtime.presented(CLOCK_HEADER_ID);
    let duration = runtime.presented(&duration_id(0));
    assert!(clock.is_some(), "the clock header shows");
    assert!(duration.is_some(), "the first duration shows");
    assert_eq!(
        clock.map(|(rect, _)| rect[0] + rect[2]),
        duration.map(|(rect, _)| rect[0] + rect[2])
    );
}

#[test]
fn the_artist_on_an_album_page_opens_the_artist() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &artist_link_id(ARTIST_LINK_ID, 0));
    settle(&mut runtime);
    let artist = runtime
        .state
        .browser()
        .and_then(|browser| browser.artist.as_ref())
        .map(|page| page.artist.clone());
    assert_eq!(artist, loom_domain::ArtistId::try_from("artist-0").ok());
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none())
    );
}

#[test]
fn each_artist_of_a_duet_album_opens_their_own_page() {
    for (position, expected) in [
        (0, loom_domain::ArtistId::try_from("artist-0").ok()),
        (
            1,
            loom_domain::ArtistId::try_from(crate::fixtures::DUET_PARTNER_ID).ok(),
        ),
    ] {
        let Some((mut runtime, _executor, _connector)) =
            open_album_page(FakeLibrary::with_duets(), FIRST_ALBUM)
        else {
            unreachable!("the test setup is available");
        };
        click(&mut runtime, &artist_link_id(ARTIST_LINK_ID, position));
        settle(&mut runtime);
        let artist = runtime
            .state
            .browser()
            .and_then(|browser| browser.artist.as_ref())
            .map(|page| page.artist.clone());
        assert_eq!(artist, expected);
    }
}
