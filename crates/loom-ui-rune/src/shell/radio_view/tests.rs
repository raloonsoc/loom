use loom_audio::Command;
use loom_domain::{PlaybackQueue, Settings, StationUrl, TrackOrigin};
use rune::Runtime;

use super::station_row_id;
use crate::Shell;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, PLS_STATION, PLS_STATION_URL};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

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
