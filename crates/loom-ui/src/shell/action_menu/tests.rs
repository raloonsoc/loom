use std::sync::Arc;

use loom_domain::{AlbumId, Favorite, PlaybackEvent, PlaybackState, Settings, Track};
use loom_subsonic::StarTarget;
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{MENU_KEY, MenuTarget};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::FakeConnector;
use crate::fixtures::FakeLibrary;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{open_library, pump, require_fixture, settle};

fn tracks() -> Vec<loom_domain::Track> {
    let album = require_fixture("album-0".parse::<AlbumId>().ok());
    require_fixture(FakeLibrary::default().album(&album).ok()).tracks
}

fn start_playing(
    runtime: &mut Runtime<crate::Shell>,
    executor: &Arc<ManualExecutor>,
    connector: &FakeConnector,
    track: &Track,
) {
    runtime.update(|shell, _| shell.play_tracks(vec![track.clone()], 0));
    connector.emit(PlaybackEvent::TrackStarted(track.id.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    runtime.frame(0.0);
}

#[test]
fn the_menu_stays_inside_the_window_at_every_corner() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let track = tracks().remove(0);
    for (width, height) in [(1280.0, 800.0), (600.0, 400.0), (260.0, 260.0)] {
        runtime.set_viewport((width, height), 1.0);
        for at in [
            (0.0, 0.0),
            (width, 0.0),
            (0.0, height),
            (width, height),
            (width * 0.5, 0.0),
            (width * 0.5, height),
            (0.0, height * 0.5),
            (width, height * 0.5),
        ] {
            runtime.update(|shell, tx| {
                shell.open_action_menu(MenuTarget::track(track.clone()), at, tx);
            });
            settle(&mut runtime);
            let ([x, y, w, h], _) = require_fixture(runtime.presented(MENU_KEY));
            assert!(x >= 0.0 && y >= 0.0 && x + w <= width && y + h <= height);
        }
    }
}

#[test]
fn the_favorite_shortcut_acts_on_the_open_target_and_only_while_open() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let library = &connector.library;
    let tracks = tracks();
    let target = &tracks[0];
    let favorite_key = || KeyEvent {
        key: Key::Text("l".into()),
        mods: Mods::default(),
    };
    runtime.key(favorite_key());
    pump(&mut runtime, &executor);
    assert_eq!(library.favorite_changes(), []);
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(target.clone()), (12.0, 12.0), tx);
    });
    settle(&mut runtime);
    runtime.key(favorite_key());
    pump(&mut runtime, &executor);
    assert_eq!(
        library.favorite_changes(),
        vec![(StarTarget::Track(target.id.clone()), !target.favorite)],
    );
    assert_eq!(
        runtime
            .state
            .menu_favorite(&MenuTarget::track(target.clone())),
        if target.favorite == Favorite::Unstarred {
            Favorite::Starred
        } else {
            Favorite::Unstarred
        },
    );
    assert!(runtime.find(MENU_KEY).is_none());
}

fn press(runtime: &mut rune::Runtime<crate::Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

#[test]
fn the_playlist_submenu_goes_back_and_adds_the_original_track() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let track = tracks().remove(0);
    let playlist = connector.library.stored_playlists().remove(0);
    let at = (600.0, 400.0);
    runtime.set_viewport(at, 1.0);
    runtime.update(|shell, tx| shell.open_action_menu(MenuTarget::track(track.clone()), at, tx));
    settle(&mut runtime);

    press(&mut runtime, Key::Text("a".into()));
    assert!(runtime.find("action-menu-back").is_some());
    let ([x, y, w, h], _) = require_fixture(runtime.presented(MENU_KEY));
    assert!(x >= 0.0 && y >= 0.0 && x + w <= at.0 && y + h <= at.1);
    press(&mut runtime, Key::Escape);
    assert!(runtime.find("action-menu-back").is_none());
    assert!(runtime.find(MENU_KEY).is_some());
    press(&mut runtime, Key::Text("a".into()));
    press(&mut runtime, Key::Down);
    press(&mut runtime, Key::Enter);
    pump(&mut runtime, &executor);

    let updated = require_fixture(connector.library.playlist(&playlist.playlist.id).ok());
    assert_eq!(updated.tracks.len(), playlist.tracks.len() + 1);
    assert_eq!(
        updated.tracks.last().map(|added| &added.id),
        Some(&track.id)
    );
    assert!(runtime.find(MENU_KEY).is_none());
}

#[test]
fn arrow_keys_play_next_and_the_queue_shortcut_appends() {
    use loom_audio::Command;
    use loom_domain::QueuePlacement;

    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let tracks = tracks();
    start_playing(&mut runtime, &executor, &connector, &tracks[0]);
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(tracks[1].clone()), (12.0, 12.0), tx);
    });
    settle(&mut runtime);
    press(&mut runtime, Key::Down);
    press(&mut runtime, Key::Down);
    press(&mut runtime, Key::Enter);
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(tracks[2].clone()), (12.0, 12.0), tx);
    });
    settle(&mut runtime);
    press(&mut runtime, Key::Text("q".into()));

    let commands = connector.player.commands();
    assert!(
        matches!(commands.first(), Some(Command::Play(queue)) if queue.current() == Some(&tracks[0]))
    );
    assert!(
        matches!(&commands[1], Command::Insert { tracks: inserted, placement: QueuePlacement::Next } if inserted == &tracks[1..2])
    );
    assert!(
        matches!(&commands[2], Command::Insert { tracks: inserted, placement: QueuePlacement::Last } if inserted == &tracks[2..3])
    );
    assert!(runtime.find(MENU_KEY).is_none());
}

#[test]
fn queueing_an_album_appends_all_tracks_in_order() {
    use loom_audio::Command;
    use loom_domain::QueuePlacement;

    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let album = require_fixture(AlbumId::try_from("album-1").ok());
    let detail = require_fixture(connector.library.album(&album).ok());
    start_playing(&mut runtime, &executor, &connector, &tracks()[0]);
    runtime.update(|shell, tx| {
        shell.open_action_menu(
            MenuTarget::Album(Box::new(detail.album.clone())),
            (12.0, 12.0),
            tx,
        );
    });
    settle(&mut runtime);
    press(&mut runtime, Key::Text("q".into()));
    pump(&mut runtime, &executor);
    assert!(matches!(
        connector.player.commands().last(), Some(Command::Insert { tracks, placement: QueuePlacement::Last }) if tracks == &detail.tracks
    ));
}

#[test]
fn the_menu_rises_into_position_on_open() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let track = tracks().remove(0);
    runtime.update(|shell, tx| {
        shell.open_action_menu(MenuTarget::track(track), (60.0, 60.0), tx);
    });
    runtime.frame(0.0);
    let initial = require_fixture(runtime.presented(MENU_KEY)).0;
    assert!(crate::shell::test_support::backdrop_blur(&runtime, MENU_KEY) > 0.0);
    settle(&mut runtime);
    let rest = require_fixture(runtime.presented(MENU_KEY)).0;
    assert!(initial[1] > rest[1]);
}

#[test]
fn each_target_offers_only_the_commands_that_apply() {
    use super::MenuCommand;

    let labels = |target: &MenuTarget, sharing| {
        MenuCommand::available(target, sharing)
            .into_iter()
            .map(|command| command.label(Favorite::Unstarred))
            .collect::<Vec<_>>()
    };
    let track = tracks().remove(0);
    let album = "album-0".parse::<AlbumId>().ok();
    let album = require_fixture(FakeLibrary::default().album(&require_fixture(album)).ok()).album;
    let song = MenuTarget::track(track);
    assert!(labels(&song, false).contains(&"Start mix"));
    assert!(!labels(&song, false).contains(&"Share link"));
    assert!(labels(&song, true).contains(&"Share link"));
    assert!(!labels(&song, true).contains(&"Remove from playlist"));
    assert!(!labels(&MenuTarget::Album(Box::new(album)), true).contains(&"Start mix"));
}
