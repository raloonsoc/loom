use std::sync::Arc;

use loom_domain::{Favorite, PlaybackEvent, PlaybackState};
use rune::{Env, Runtime};

use super::player_bar::EVENT_POLL_INTERVAL;
use super::test_support::{
    albums_settings, click, manual_app, open_album_page, open_library, pump, require_fixture,
    settle, startup,
};
use super::{Shell, Startup};
use crate::ServerConnector;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, LONG_TRACK_TITLE, MemorySettings, saved_server};
use crate::keymap::{
    NEXT_TRACK_KEYS, REFRESH_LIBRARY_KEYS, TOGGLE_PLAYBACK_KEYS, TOGGLE_SHUFFLE_KEYS,
    shortcut_keycaps,
};

const ALBUM_KEY: &str = "album-0";
const NARROW_SIZE: (f32, f32) = (640.0, 800.0);

fn help(runtime: &Runtime<Shell>, key: &str) -> Option<String> {
    let element = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key));
    require_fixture(element).help
}

fn with_keys(label: &str, keys: &str) -> String {
    format!("{label} {}", shortcut_keycaps(keys).join(" "))
}

fn playing() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let album = require_fixture(loom_domain::AlbumId::try_from(ALBUM_KEY).ok());
    let tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    let track = require_fixture(tracks.first().map(|track| track.id.clone()));
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    deliver(&mut runtime, &executor, &connector, PlaybackState::Playing);
    (runtime, executor, connector)
}

fn deliver(
    runtime: &mut Runtime<Shell>,
    executor: &ManualExecutor,
    connector: &FakeConnector,
    state: PlaybackState,
) {
    connector.emit(PlaybackEvent::StateChanged(state));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn the_play_button_help_follows_the_playback_state_and_shows_its_shortcut() {
    let (mut runtime, executor, connector) = playing();
    assert_eq!(
        help(&runtime, "player-toggle"),
        Some(with_keys("Pause", TOGGLE_PLAYBACK_KEYS))
    );

    deliver(&mut runtime, &executor, &connector, PlaybackState::Paused);

    assert_eq!(
        help(&runtime, "player-toggle"),
        Some(with_keys("Play", TOGGLE_PLAYBACK_KEYS))
    );
}

#[test]
fn the_transport_buttons_explain_their_action_and_mode() {
    let (mut runtime, _, _) = playing();
    assert_eq!(
        help(&runtime, "player-next"),
        Some(with_keys("Next track", NEXT_TRACK_KEYS))
    );
    assert_eq!(
        help(&runtime, "player-shuffle"),
        Some(with_keys("Turn on shuffle", TOGGLE_SHUFFLE_KEYS))
    );
    for key in ["player-previous", "player-repeat", "player-expand"] {
        assert!(help(&runtime, key).is_some(), "{key}");
    }

    click(&mut runtime, "player-shuffle");
    click(&mut runtime, "player-repeat");
    settle(&mut runtime);

    assert_eq!(
        help(&runtime, "player-shuffle"),
        Some(with_keys("Turn off shuffle", TOGGLE_SHUFFLE_KEYS))
    );
    assert!(
        help(&runtime, "player-repeat").is_some_and(|help| help.starts_with("Repeat one")),
        "repeat explains the next mode"
    );
}

#[test]
fn title_bar_and_sidebar_icon_buttons_carry_help() {
    let (runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), albums_settings()));

    assert_eq!(
        help(&runtime, "title-bar-refresh"),
        Some(with_keys("Refresh library", REFRESH_LIBRARY_KEYS))
    );
    assert_eq!(
        help(&runtime, "album-layout-grid").as_deref(),
        Some("Grid view")
    );
    assert_eq!(
        help(&runtime, "album-layout-list").as_deref(),
        Some("List view")
    );
    assert_eq!(
        help(&runtime, "sidebar-new-playlist").as_deref(),
        Some("New playlist")
    );
    assert_eq!(help(&runtime, "shuffle-library"), None);
}

#[test]
fn album_heart_and_more_buttons_carry_help_and_a_track_heart_follows_its_state() {
    let (mut runtime, executor, _) =
        require_fixture(open_album_page(FakeLibrary::default(), ALBUM_KEY));
    for key in ["album-heart", "album-more", "album-track-more-0"] {
        assert!(help(&runtime, key).is_some(), "{key}");
    }
    let before = help(&runtime, "album-track-heart-0");

    click(&mut runtime, "album-track-heart-0");
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let label = |favorite| match favorite {
        Favorite::Starred => Some("Remove from favorites".to_owned()),
        Favorite::Unstarred => Some("Add to favorites".to_owned()),
    };
    assert_eq!(before, label(Favorite::Unstarred));
    assert_eq!(
        help(&runtime, "album-track-heart-0"),
        label(Favorite::Starred)
    );
}

fn narrow_album_page(library: FakeLibrary) -> Runtime<Shell> {
    let connector: Arc<dyn ServerConnector> = Arc::new(FakeConnector::with_library(library));
    let startup = Startup {
        saved_server: saved_server().ok(),
        settings: albums_settings(),
        ..startup()
    };
    let (app, executor) = manual_app(startup, connector, Arc::new(MemorySettings::default()));
    let mut runtime = app.headless_runtime(NARROW_SIZE, Env::default());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, ALBUM_KEY);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    runtime
}

#[test]
fn a_truncated_track_title_shows_the_full_text_as_help() {
    let runtime = narrow_album_page(FakeLibrary::with_long_titles());

    let title = runtime
        .elements()
        .into_iter()
        .find(|element| element.text_cut && element.text.as_deref() == Some(LONG_TRACK_TITLE));
    let title = require_fixture(title);

    assert_eq!(title.help.as_deref(), Some(LONG_TRACK_TITLE));
}

#[test]
fn a_title_that_fits_has_no_help() {
    let (runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), albums_settings()));

    let title = runtime
        .elements()
        .into_iter()
        .find(|element| element.text.as_deref() == Some("Album 00000"));
    let title = require_fixture(title);

    assert!(!title.text_cut);
    assert_eq!(title.help, None);
}
