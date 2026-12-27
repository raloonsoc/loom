use loom_audio::Command;
use loom_domain::{AlbumId, MotionPreference, PlaybackEvent, PlaybackState, Settings};
use rune::Runtime;

use super::Shell;
use super::player_bar::EVENT_POLL_INTERVAL;
use super::test_support::{albums_settings, open_library, pump, require_fixture, settle};
use crate::fixtures::FakeLibrary;

const HEADER_BUTTON_KEY: &str = "shuffle-library";
const TILE_KEY: &str = "album-0";
const TILE_TOGGLE_KEY: &str = "album-card-toggle";
const BUTTON_SCALE: f32 = 0.96;
const SURFACE_SCALE: f32 = 0.98;
const SPRING_FRAMES: usize = 60;
const FRAME: f64 = 1.0 / 60.0;
const TOLERANCE: f32 = 0.05;
const OUTSIDE: (f32, f32) = (1.0, 1.0);

fn width(runtime: &Runtime<Shell>, key: &str) -> f32 {
    let element = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key));
    require_fixture(element).rect[2]
}

fn hover(runtime: &mut Runtime<Shell>, key: &str) -> (f32, f32) {
    let ([x, y, width, height], _) = require_fixture(runtime.presented(key));
    let center = (x + width / 2.0, y + height / 2.0);
    runtime.pointer_move(center.0, center.1);
    settle(runtime);
    center
}

fn run_springs(runtime: &mut Runtime<Shell>) {
    for _ in 0..SPRING_FRAMES {
        runtime.frame(FRAME);
    }
}

fn hold(runtime: &mut Runtime<Shell>, point: (f32, f32)) {
    runtime.pointer_down(point.0, point.1);
    run_springs(runtime);
}

fn let_go(runtime: &mut Runtime<Shell>) {
    runtime.pointer_move(OUTSIDE.0, OUTSIDE.1);
    runtime.pointer_up(OUTSIDE.0, OUTSIDE.1);
    run_springs(runtime);
}

fn assert_shrinks_while_held(runtime: &mut Runtime<Shell>, key: &str, scale: f32) {
    let point = hover(runtime, key);
    let resting = width(runtime, key);
    hold(runtime, point);
    let held = width(runtime, key);
    assert!(
        (held - resting * scale).abs() <= TOLERANCE,
        "{key} is {held} wide while held, resting at {resting}"
    );
    let_go(runtime);
    hover(runtime, key);
    let released = width(runtime, key);
    assert!(
        (released - resting).abs() <= TOLERANCE,
        "{key} is {released} wide after release, resting at {resting}"
    );
}

#[test]
fn a_held_header_button_and_album_tile_shrink_and_spring_back() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    assert_shrinks_while_held(&mut runtime, HEADER_BUTTON_KEY, BUTTON_SCALE);
    assert_shrinks_while_held(&mut runtime, TILE_KEY, SURFACE_SCALE);
}

#[test]
fn holding_a_button_inside_a_tile_does_not_shrink_the_tile() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let album = require_fixture(AlbumId::try_from(TILE_KEY).ok());
    let tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    let track = require_fixture(tracks.first().map(|track| track.id.clone()));
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let point = hover(&mut runtime, TILE_TOGGLE_KEY);
    let tile = width(&runtime, TILE_KEY);
    let toggle = width(&runtime, TILE_TOGGLE_KEY);
    hold(&mut runtime, point);
    assert!(width(&runtime, TILE_TOGGLE_KEY) < toggle);
    assert!((width(&runtime, TILE_KEY) - tile).abs() <= TOLERANCE);
    runtime.pointer_up(point.0, point.1);
    run_springs(&mut runtime);
    assert!(connector.player.commands().contains(&Command::Pause));
}

#[test]
fn with_reduced_motion_a_held_button_and_tile_keep_their_size() {
    let settings = Settings {
        motion: MotionPreference::Reduced,
        ..albums_settings()
    };
    let (mut runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), settings));
    for key in [HEADER_BUTTON_KEY, TILE_KEY] {
        let point = hover(&mut runtime, key);
        let resting = width(&runtime, key);
        hold(&mut runtime, point);
        assert!((width(&runtime, key) - resting).abs() <= TOLERANCE, "{key}");
        let_go(&mut runtime);
    }
}
