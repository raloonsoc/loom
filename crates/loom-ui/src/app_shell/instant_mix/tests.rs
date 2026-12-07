use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
use loom_audio::Command;
use loom_domain::{AlbumId, ArtistId, Track, TrackId};

use super::{MixSeed, NO_TRACK_MIX};
use crate::app_shell::AppShell;
use crate::app_shell::album_detail::track_id;
use crate::app_shell::album_grid::SHUFFLE_LIBRARY_ID;
use crate::app_shell::artist_page::START_MIX_ID;
use crate::app_shell::test_support::{
    FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, MIX_SONGS, click, open_first_album_from,
    open_shell, saved_server,
};

const FIRST_ALBUM: &str = "album-0";
const SEED_TRACK: usize = 2;
const ARTIST: &str = "artist-0";

fn seed_track() -> Option<Track> {
    let album = AlbumId::try_from(FIRST_ALBUM).ok()?;
    FakeLibrary::tracks(&album).ok()?.get(SEED_TRACK).cloned()
}

fn played(connector: &FakeConnector) -> Option<(Track, Vec<Track>)> {
    connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some((
                queue.current()?.clone(),
                queue.upcoming().cloned().collect(),
            )),
            _ => None,
        })
}

fn from_mix_artists(tracks: &[Track]) -> bool {
    !tracks.is_empty()
        && tracks.iter().all(|track| {
            track
                .artists
                .display
                .as_deref()
                .is_some_and(|artist| artist.starts_with(MIX_ARTIST_PREFIX))
        })
}

fn start_track_mix(
    cx: &mut TestAppContext,
    library: FakeLibrary,
) -> Option<(AnyWindowHandle, Entity<AppShell>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let opened = open_first_album_from(cx, Arc::clone(&connector))?;
    cx.run_until_parked();
    cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        window.right_click(track_id(SEED_TRACK), cx);
    })
    .ok()?;
    cx.run_until_parked();
    cx.update_window(opened.window, |_, window, cx| window.press("m", cx))
        .ok()?;
    cx.run_until_parked();
    Some((opened.window, opened.shell, connector))
}

#[gpui::test]
fn starting_a_mix_from_a_song_queues_similar_songs_from_other_artists(cx: &mut TestAppContext) {
    let started = start_track_mix(cx, FakeLibrary::default());
    assert!(started.is_some(), "the album opens");
    let Some((_, _, connector)) = started else {
        return;
    };

    let queued = played(&connector);

    assert_eq!(
        queued.as_ref().map(|(current, _)| current.id.clone()),
        seed_track().map(|track| track.id)
    );
    let upcoming = queued.map_or_else(Vec::new, |(_, upcoming)| upcoming);
    assert_eq!(upcoming.len(), MIX_SONGS);
    assert!(from_mix_artists(&upcoming));
}

#[gpui::test]
fn a_song_without_similar_songs_explains_it_and_keeps_the_queue(cx: &mut TestAppContext) {
    let started = start_track_mix(cx, FakeLibrary::without_last_fm());
    assert!(started.is_some(), "the album opens");
    let Some((_, shell, connector)) = started else {
        return;
    };

    let notice = cx.read(|cx| {
        shell
            .read(cx)
            .notice
            .as_ref()
            .map(|notice| notice.message.to_string())
    });

    assert_eq!(played(&connector), None);
    assert_eq!(notice.as_deref(), Some(NO_TRACK_MIX));
}

#[gpui::test]
fn shuffle_library_plays_random_songs(cx: &mut TestAppContext) {
    let connector = Arc::new(FakeConnector::default());
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, Arc::clone(&connector), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, _)) = opened else { return };
    cx.run_until_parked();

    assert!(click(cx, window, SHUFFLE_LIBRARY_ID).is_some());
    cx.run_until_parked();

    let queued = played(&connector);
    let songs: Vec<Track> = queued.map_or_else(Vec::new, |(current, upcoming)| {
        std::iter::once(current).chain(upcoming).collect()
    });
    assert_eq!(songs.len(), MIX_SONGS);
    assert!(from_mix_artists(&songs));
}

#[gpui::test]
fn an_artist_mix_plays_songs_similar_to_the_artist(cx: &mut TestAppContext) {
    let connector = Arc::new(FakeConnector::default());
    let opened = saved_server()
        .ok()
        .and_then(|server| open_shell(cx, Arc::clone(&connector), Some(server)).ok());
    assert!(opened.is_some(), "the library opens");
    let Some((window, shell)) = opened else {
        return;
    };
    cx.run_until_parked();
    let artist = ArtistId::try_from(ARTIST);
    assert!(artist.is_ok());
    let Ok(artist) = artist else { return };

    let opened_artist = cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_artist(artist, window, cx));
    });
    assert!(opened_artist.is_ok());
    cx.run_until_parked();
    assert!(click(cx, window, START_MIX_ID).is_some());
    cx.run_until_parked();

    let queued = played(&connector);
    assert!(queued.is_some_and(|(current, upcoming)| {
        from_mix_artists(&[current]) && from_mix_artists(&upcoming)
    }));
}

#[test]
fn a_track_mix_starts_with_the_seed_and_skips_it_among_the_similar_songs() {
    let seed = seed_track();
    assert!(seed.is_some());
    let Some(seed) = seed else { return };
    let similar = TrackId::try_from("similar").map(|id| Track { id, ..seed.clone() });
    assert!(similar.is_ok());
    let Ok(similar) = similar else { return };

    let queue = MixSeed::Track(Box::new(seed.clone())).queue(vec![seed.clone(), similar.clone()]);

    assert_eq!(queue, Some(vec![seed, similar]));
}

#[test]
fn a_track_mix_without_other_songs_is_unavailable() {
    let seed = seed_track();
    assert!(seed.is_some());
    let Some(seed) = seed else { return };

    assert_eq!(
        MixSeed::Track(Box::new(seed.clone())).queue(vec![seed]),
        None
    );
    assert_eq!(MixSeed::Library.queue(Vec::new()), None);
}
