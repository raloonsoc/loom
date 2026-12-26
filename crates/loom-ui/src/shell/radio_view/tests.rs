use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackQueue, PlaybackState, Settings, StationUrl, TrackOrigin};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::station_row_id;
use crate::Shell;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, PLS_STATION, PLS_STATION_URL};
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const LIVE_LABEL: &str = "LIVE";
const PROGRESS_KEY: &str = "player-progress";

type Opened = (
    Runtime<Shell>,
    std::sync::Arc<ManualExecutor>,
    std::sync::Arc<FakeConnector>,
);

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_library(library, Settings::default()))
}

#[test]
fn lists_the_servers_stations() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    click(&mut runtime, LibraryView::Radio.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let names = runtime
        .state
        .browser()
        .and_then(|browser| browser.extras.radio.station_names());
    assert_eq!(
        names.and_then(|names| names.first().cloned()),
        Some(PLS_STATION.to_owned())
    );
}

#[test]
fn playing_a_station_queues_its_playlist_url_as_a_live_track() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    click(&mut runtime, LibraryView::Radio.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, &station_row_id(0));
    pump(&mut runtime, &executor);
    let queued = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        });
    let current = queued.as_ref().and_then(PlaybackQueue::current);
    assert_eq!(current.map(|track| track.title.as_str()), Some(PLS_STATION));
    assert_eq!(
        current.map(|track| track.origin.clone()),
        StationUrl::try_from(PLS_STATION_URL)
            .ok()
            .map(TrackOrigin::Radio)
    );
    assert_eq!(queued.map(|queue| queue.upcoming().count()), Some(0));
}

#[test]
fn a_playing_station_shows_live_and_cannot_be_sought() {
    let (mut runtime, executor, connector) = open(FakeLibrary::default());
    click(&mut runtime, LibraryView::Radio.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    click(&mut runtime, &station_row_id(0));
    pump(&mut runtime, &executor);
    let started = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => queue.current().map(|track| track.id.clone()),
            _ => None,
        });
    let Some(track) = started else {
        unreachable!("the station is queued");
    };
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime
            .elements()
            .iter()
            .any(|element| element.text.as_deref() == Some(LIVE_LABEL)),
        "the player bar shows LIVE"
    );
    assert!(
        runtime.state.now_playing().is_none(),
        "a live station has no album to mark"
    );

    let before = connector.player.commands().len();
    runtime.key(KeyEvent {
        key: Key::Right,
        mods: Mods::SHIFT,
    });
    runtime.frame(0.0);
    if let Some(([x, y, width, height], _)) = runtime.presented(PROGRESS_KEY) {
        let y = y + height / 2.0;
        runtime.pointer_down(x + width * 0.25, y);
        runtime.pointer_move(x + width * 0.75, y);
        runtime.pointer_up(x + width * 0.75, y);
        runtime.frame(0.0);
    }
    let sought = connector
        .player
        .commands()
        .into_iter()
        .skip(before)
        .any(|command| matches!(command, Command::Seek(_)));
    assert!(!sought, "a live station ignores seek requests");
}

#[test]
fn a_server_without_radio_hides_the_entry_and_shows_no_error() {
    let (runtime, _executor, _connector) = open(FakeLibrary::without_radio());
    assert!(runtime.find(LibraryView::Radio.entry_id()).is_none());
    assert!(runtime.state.notice.is_none());
    assert!(runtime.find(LibraryView::Albums.entry_id()).is_some());
}

#[test]
fn refreshing_radio_reloads_without_clearing_the_stations() {
    let (mut runtime, executor, _connector) = open(FakeLibrary::default());
    click(&mut runtime, LibraryView::Radio.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    executor.hold(super::RADIO_TASK);
    click(&mut runtime, LibraryView::Radio.entry_id());
    runtime.update(|shell, _| shell.refresh_library());
    settle(&mut runtime);
    let names = runtime.state.browser().map_or_else(
        || (false, None),
        |browser| {
            (
                browser.extras.radio.loading.is_some(),
                browser.extras.radio.station_names(),
            )
        },
    );
    assert!(names.0, "the refresh is waiting on the server");
    assert!(names.1.is_some_and(|names| !names.is_empty()));
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let names = runtime
        .state
        .browser()
        .and_then(|browser| browser.extras.radio.station_names());
    assert!(names.is_some_and(|names| !names.is_empty()));
}
