use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Entity, TestAppContext};
use loom_domain::{
    ArtistCredits, ArtistId, CreditedArtist, PlaybackEvent, PlaybackState, Track, TrackId,
};

use std::sync::Arc;

use crate::app_shell::album_detail::ARTIST_LINK_ID as ALBUM_ARTIST_LINK_ID;
use crate::app_shell::album_grid::card_artist_id;
use crate::app_shell::artist_links::artist_link_id;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::player_bar::ARTIST_LINK_ID as PLAYER_ARTIST_LINK_ID;
use crate::app_shell::player_bar::tests::{deliver, start_first_track};
use crate::app_shell::playlist_page::TRACKS_LIST_ID;
use crate::app_shell::playlist_shelf::entry_id;
use crate::app_shell::test_support::{
    DUET_PARTNER_ID, FakeConnector, FakeLibrary, click, open_first_album, open_first_album_from,
    open_shell, saved_server,
};
use crate::app_shell::track_table::{ARTIST_LINK_ID as ROW_ARTIST_LINK_ID, row_id};
use crate::app_shell::{AppShell, Screen};

const ARTIST: &str = "artist-0";
const LINKED_TRACK: &str = "linked-track";

fn shown_artist(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<(ArtistId, bool)> {
    cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => browser
            .artist
            .as_ref()
            .map(|(page, _)| (page.read(cx).id().clone(), browser.album.is_some())),
        Screen::Library { .. } | Screen::Connect(_) => None,
    })
}

fn artist() -> Option<ArtistId> {
    ArtistId::try_from(ARTIST).ok()
}

#[gpui::test]
fn the_artist_on_an_album_page_opens_the_artist(cx: &mut TestAppContext) {
    let opened = open_first_album(cx);
    assert!(opened.is_some(), "the album opens");
    let Some(opened) = opened else { return };
    cx.run_until_parked();

    assert!(click(cx, opened.window, artist_link_id(ALBUM_ARTIST_LINK_ID, 0)).is_some());
    cx.run_until_parked();

    assert_eq!(
        shown_artist(&opened.shell, cx),
        artist().map(|id| (id, false))
    );
}

#[gpui::test]
fn the_artist_under_an_album_card_opens_the_artist_not_the_album(cx: &mut TestAppContext) {
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, std::sync::Arc::default(), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();

    assert!(click(cx, window, card_artist_id(0)).is_some());
    cx.run_until_parked();

    assert_eq!(shown_artist(&shell, cx), artist().map(|id| (id, false)));
}

#[gpui::test]
fn the_artist_of_the_playing_song_opens_the_artist(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "a track starts");
    let Some((opened, bar)) = started else { return };
    let track = FakeLibrary::playlist_track(0, 0).ok().and_then(|track| {
        Some(Track {
            id: TrackId::try_from(LINKED_TRACK).ok()?,
            artists: ArtistCredits::from(CreditedArtist {
                id: artist(),
                name: track.artists.display.clone()?,
            }),
            ..track
        })
    });
    assert!(track.is_some());
    let Some(track) = track else { return };
    let id = track.id.clone();

    cx.update(|cx| bar.update(cx, |bar, _| bar.play(vec![track], 0)));
    deliver(
        &opened,
        cx,
        vec![
            PlaybackEvent::TrackStarted(id),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
        ],
    );
    assert!(click(cx, opened.window, artist_link_id(PLAYER_ARTIST_LINK_ID, 0)).is_some());
    cx.run_until_parked();

    assert_eq!(
        shown_artist(&opened.shell, cx),
        artist().map(|id| (id, false))
    );
}

#[gpui::test]
fn each_artist_of_a_duet_album_opens_their_own_page(cx: &mut TestAppContext) {
    let credited = [(0, artist()), (1, ArtistId::try_from(DUET_PARTNER_ID).ok())];
    for (position, expected) in credited {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_duets()));
        let opened = open_first_album_from(cx, connector);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        cx.run_until_parked();

        let link = artist_link_id(ALBUM_ARTIST_LINK_ID, position);
        assert!(click(cx, opened.window, link).is_some());
        cx.run_until_parked();

        assert_eq!(
            shown_artist(&opened.shell, cx),
            expected.map(|id| (id, false))
        );
    }
}

#[gpui::test]
fn the_artist_in_a_playlist_row_opens_the_artist(cx: &mut TestAppContext) {
    let opened = open_first_album(cx);
    assert!(opened.is_some(), "the album opens");
    let Some(opened) = opened else { return };
    assert!(click(cx, opened.window, entry_id(0)).is_some());

    let clicked = cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        window
            .within(row_id(TRACKS_LIST_ID, 0))
            .click(artist_link_id(ROW_ARTIST_LINK_ID, 0), cx);
    });
    assert!(clicked.is_ok());
    cx.run_until_parked();

    assert_eq!(
        shown_artist(&opened.shell, cx),
        artist().map(|id| (id, false))
    );
}
