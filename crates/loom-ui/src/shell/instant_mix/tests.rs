use std::sync::Arc;
use std::time::SystemTime;

use loom_audio::Command;
use loom_domain::{
    AlbumId, ArtistId, ModeMemory, RepeatMode, Settings, ShuffleMode, StartView, Track, TrackId,
};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{MIX_SIZE, MIX_TASK, MixSeed, NO_TRACK_MIX};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, MIX_SONGS, MemorySettings, saved_server,
};
use crate::shell::action_menu::MenuTarget;
use crate::shell::library::open_session;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{open_library, pump, require_fixture, settle};
use crate::shell::{Page, Shell, Startup};
use crate::{ServerConnector, SettingsStore};

const FIRST_ALBUM: &str = "album-0";
const SEED_TRACK: usize = 2;
const ARTIST: &str = "artist-0";
const MENU_AT: (f32, f32) = (12.0, 12.0);

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn albums_settings() -> Settings {
    Settings {
        start_view: StartView::Albums,
        ..Settings::default()
    }
}

fn seed_track() -> Option<Track> {
    let album = AlbumId::try_from(FIRST_ALBUM).ok()?;
    FakeLibrary::default()
        .album(&album)
        .ok()?
        .tracks
        .get(SEED_TRACK)
        .cloned()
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

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_library(library, albums_settings()))
}

fn press_menu_key(runtime: &mut Runtime<Shell>, key: &'static str) {
    runtime.key(KeyEvent {
        key: Key::Text(key.into()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
}

#[test]
fn starting_a_mix_from_a_song_queues_similar_songs_from_other_artists() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    let seed = require_fixture(seed_track());
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(seed.clone()), MENU_AT, tx);
    });
    settle(&mut runtime);
    press_menu_key(&mut runtime, "m");
    pump(&mut runtime, &executor);

    let queued = played(&connector);
    assert_eq!(
        queued.as_ref().map(|(current, _)| current.id.clone()),
        Some(seed.id)
    );
    let upcoming = queued.map_or_else(Vec::new, |(_, upcoming)| upcoming);
    assert_eq!(upcoming.len(), MIX_SONGS);
    assert!(from_mix_artists(&upcoming));
}

#[test]
fn a_song_without_similar_songs_explains_it_and_keeps_the_queue() {
    let (mut runtime, executor, connector) = open(FakeLibrary::without_last_fm());
    let seed = require_fixture(seed_track());
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(seed), MENU_AT, tx);
    });
    settle(&mut runtime);
    press_menu_key(&mut runtime, "m");
    pump(&mut runtime, &executor);

    assert_eq!(played(&connector), None);
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(NO_TRACK_MIX)
    );
}

#[test]
fn an_artist_mix_plays_songs_similar_to_the_artist() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.start_mix(MixSeed::Artist(artist)));
    pump(&mut runtime, &executor);

    let queued = played(&connector);
    assert!(queued.is_some_and(|(current, upcoming)| {
        from_mix_artists(&[current]) && from_mix_artists(&upcoming)
    }));
}

fn albums_of(tracks: &[Track]) -> Vec<AlbumId> {
    let mut albums: Vec<AlbumId> = tracks
        .iter()
        .filter_map(|track| track.album_id.clone())
        .collect();
    albums.dedup();
    albums
}

#[test]
fn an_artist_the_server_knows_nothing_like_gets_a_mix_of_their_own_songs() {
    let (mut runtime, executor, connector) =
        open(FakeLibrary::without_last_fm().with_albums_per_artist(3));
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.start_mix(MixSeed::Artist(artist.clone())));
    pump(&mut runtime, &executor);

    let (current, upcoming) = require_fixture(played(&connector));
    let queued: Vec<Track> = std::iter::once(current).chain(upcoming).collect();
    let own = require_fixture(connector.library.artist(&artist).ok()).albums;
    let expected: usize = own
        .iter()
        .filter_map(|album| connector.library.album(&album.id).ok())
        .map(|detail| detail.tracks.len())
        .sum();
    assert_eq!(queued.len(), expected.min(usize::from(MIX_SIZE)));
    assert!(albums_of(&queued).len() > own.len(), "the songs are mixed");
    assert!(runtime.state.notice.is_none());
}

#[test]
fn an_artist_plays_their_top_songs_or_all_of_their_albums_from_the_newest() {
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    for (library, top) in [
        (FakeLibrary::default(), true),
        (
            FakeLibrary::without_last_fm().with_albums_per_artist(9),
            false,
        ),
    ] {
        let (mut runtime, executor, connector) = open(library);
        runtime.update(|shell, _| shell.play_artist(artist.clone(), "Artist 0".to_owned()));
        pump(&mut runtime, &executor);
        let (current, upcoming) = require_fixture(played(&connector));
        let queued: Vec<Track> = std::iter::once(current).chain(upcoming).collect();
        if top {
            assert_eq!(queued.len(), MIX_SONGS);
            continue;
        }
        let detail = require_fixture(connector.library.artist(&artist).ok()).newest_first();
        let expected: Vec<AlbumId> = detail.albums.iter().map(|album| album.id.clone()).collect();
        assert_eq!(albums_of(&queued), expected);
    }
}

#[test]
fn an_artist_without_songs_explains_it_and_keeps_the_queue() {
    let library = FakeLibrary::without_last_fm().with_albums_per_artist(0);
    let (mut runtime, executor, connector) = open(library);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    for (mix, message) in [
        (true, "No mix is available for this artist."),
        (false, "This artist has no songs."),
    ] {
        let artist = artist.clone();
        runtime.update(move |shell, _| {
            if mix {
                shell.start_mix(MixSeed::Artist(artist));
            } else {
                shell.play_artist(artist, "Artist 0".to_owned());
            }
        });
        pump(&mut runtime, &executor);
        assert_eq!(played(&connector), None);
        let notice = runtime.state.notice.as_ref();
        assert_eq!(notice.map(|notice| notice.message.as_str()), Some(message));
    }
}

#[test]
fn a_mix_requested_twice_does_not_start_twice() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    executor.hold(MIX_TASK);
    runtime.update(|shell, _| {
        shell.start_mix(MixSeed::Library);
        shell.start_mix(MixSeed::Library);
    });
    executor.release();
    pump(&mut runtime, &executor);

    let plays = connector
        .player
        .commands()
        .into_iter()
        .filter(|command| matches!(command, Command::Play(_)))
        .count();
    assert_eq!(plays, 1);
    let queued = played(&connector);
    assert_eq!(
        queued.map(|(current, upcoming)| { std::iter::once(current).chain(upcoming).count() }),
        Some(MIX_SONGS)
    );
}

#[test]
fn a_mix_requested_before_switching_servers_is_dropped() {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::default()));
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as Arc<dyn ServerConnector>;
    let Some(server) = saved_server().ok() else {
        unreachable!("the test setup is available");
    };
    let startup = Startup {
        saved_server: Some(server.clone()),
        settings: albums_settings(),
        output_device: None,
        updater: None,
        media: None,
    };
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let (mut runtime, executor) =
        crate::shell::test_support::manual_runtime(startup, connection, store);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    executor.hold(MIX_TASK);
    runtime.update(|shell, _| shell.start_mix(MixSeed::Library));

    let Some(session) = connector.resume(server).ok() else {
        unreachable!("the test setup is available");
    };
    runtime.update(move |shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Albums),
            SystemTime::now(),
        );
    });
    executor.release();
    pump(&mut runtime, &executor);

    let plays = connector
        .player
        .commands()
        .into_iter()
        .filter(|command| matches!(command, Command::Play(_)))
        .count();
    assert_eq!(plays, 0);
}

#[test]
fn a_track_mix_starts_with_the_seed_and_skips_it_among_the_similar_songs() {
    let seed = require_fixture(seed_track());
    let similar = TrackId::try_from("similar").map(|id| Track { id, ..seed.clone() });
    let Ok(similar) = similar else {
        unreachable!("the fixture track is valid");
    };

    let queue = MixSeed::Track(Box::new(seed.clone())).queue(vec![seed.clone(), similar.clone()]);

    assert_eq!(queue, Some(vec![seed, similar]));
}

#[test]
fn a_track_mix_without_other_songs_is_unavailable() {
    let seed = require_fixture(seed_track());

    assert_eq!(
        MixSeed::Track(Box::new(seed.clone())).queue(vec![seed]),
        None
    );
    assert_eq!(MixSeed::Library.queue(Vec::new()), None);
}

#[test]
fn the_shuffle_size_is_the_gpui_mix_size() {
    assert_eq!(MIX_SIZE, 50);
}

#[test]
fn a_mix_respects_the_mode_memory_setting() {
    for (mode_memory, expected_shuffle, expected_repeat) in [
        (ModeMemory::Forget, ShuffleMode::Off, RepeatMode::Off),
        (ModeMemory::Remember, ShuffleMode::On, RepeatMode::All),
    ] {
        let settings = Settings {
            mode_memory,
            shuffle: ShuffleMode::On,
            repeat: RepeatMode::All,
            start_view: StartView::Albums,
            ..Settings::default()
        };
        let (mut runtime, executor, connector) =
            require_fixture(open_library(FakeLibrary::default(), settings));
        runtime.update(|shell, _| shell.start_mix(MixSeed::Library));
        pump(&mut runtime, &executor);
        let queued =
            connector
                .player
                .commands()
                .into_iter()
                .rev()
                .find_map(|command| match command {
                    Command::Play(queue) => Some(queue),
                    _ => None,
                });
        assert_eq!(
            queued
                .as_ref()
                .map(|queue| (queue.shuffle_mode(), queue.repeat_mode())),
            Some((expected_shuffle, expected_repeat)),
            "{mode_memory:?}"
        );
    }
}
