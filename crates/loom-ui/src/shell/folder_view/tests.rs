use std::sync::Arc;
use std::time::SystemTime;

use loom_audio::Command;
use loom_domain::{AlbumId, FolderContents, PlaybackEvent, PlaybackState, ServerFeature, Settings};
use loom_subsonic::{ErrorCode, SubsonicError};
use rune::Runtime;

use super::{BACK_ID, FOLDER_LOAD_TASK, FolderLoad, PLAY_FOLDER_ID, folder_row_id, summary};
use crate::MusicLibrary;
use crate::ServerConnector;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    ALBUM_DIRECTORY, ARTIST_DIRECTORY, FakeConnector, FakeLibrary, LOOSE_TRACKS, saved_server,
};
use crate::shell::library::open_session;
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::{Page, Shell};

const FAILED_LABEL: &str = "Couldn't open this folder.";
const EMPTY_LABEL: &str = "This folder is empty.";
const LOADING_LABEL: &str = "Loading folder…";
const NESTED_TRACKS: [&str; LOOSE_TRACKS] = ["Track 0", "Track 1 (Feat. Guest)"];
const SCROLL_VIEWPORT: (f32, f32) = (1280.0, 300.0);
const WHEEL_X: f32 = 600.0;
const WHEEL_Y: f32 = 150.0;
const WHEEL_DELTA: f32 = -60.0;
const FRAME: f64 = 1.0 / 60.0;
const SETTLE_FRAMES: f64 = 0.5;
const FOLDERS_SECTION_KEY: &str = "folders-section-folders";
const SONGS_SECTION_KEY: &str = "folders-section-songs";

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

fn open(library: FakeLibrary) -> Opened {
    require_fixture(open_library(library, Settings::default()))
}

fn open_folders(library: FakeLibrary) -> Opened {
    let (mut runtime, executor, connector) = open(library);
    click(&mut runtime, LibraryView::Folders.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn shown(runtime: &Runtime<Shell>) -> Option<(Vec<String>, Vec<String>)> {
    runtime.state.browser()?.extras.folder_view.shown()
}

fn has_text(runtime: &Runtime<Shell>, expected: &str) -> bool {
    runtime
        .elements()
        .into_iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

fn open_nested(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    click(runtime, &folder_row_id(0));
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn summarizes_folders_and_songs() {
    assert_eq!(summary(2, 1), "2 folders · 1 song");
    assert_eq!(summary(0, 0), "");
}

#[test]
fn going_up_a_folder_returns_to_its_parent() {
    let (mut runtime, executor, _connector) = open_folders(FakeLibrary::default());
    assert_eq!(
        shown(&runtime),
        Some((vec![ARTIST_DIRECTORY.to_owned()], Vec::new()))
    );

    open_nested(&mut runtime, &executor);
    assert_eq!(
        shown(&runtime),
        Some((
            vec![ALBUM_DIRECTORY.to_owned()],
            NESTED_TRACKS.map(str::to_owned).to_vec()
        ))
    );

    open_nested(&mut runtime, &executor);
    assert_eq!(
        shown(&runtime).map(|(folders, tracks)| (folders, tracks.len())),
        Some((Vec::new(), 5))
    );

    click(&mut runtime, BACK_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        shown(&runtime),
        Some((
            vec![ALBUM_DIRECTORY.to_owned()],
            NESTED_TRACKS.map(str::to_owned).to_vec()
        ))
    );

    click(&mut runtime, BACK_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        shown(&runtime),
        Some((vec![ARTIST_DIRECTORY.to_owned()], Vec::new()))
    );
}

#[test]
fn playing_a_folder_queues_its_tracks_without_its_subfolders() {
    let (mut runtime, executor, connector) = open_folders(FakeLibrary::default());
    open_nested(&mut runtime, &executor);
    let expected = shown(&runtime).map(|(_, tracks)| tracks);
    assert_eq!(expected, Some(NESTED_TRACKS.map(str::to_owned).to_vec()));

    click(&mut runtime, PLAY_FOLDER_ID);

    let queued = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(
                queue
                    .current()
                    .into_iter()
                    .chain(queue.upcoming())
                    .map(|track| track.title.clone())
                    .collect::<Vec<_>>(),
            ),
            _ => None,
        });
    assert_eq!(queued, expected);
}

#[test]
fn a_server_without_folder_browsing_hides_the_entry() {
    let (runtime, _executor, _connector) = open(FakeLibrary::without_folder_browsing());

    assert!(runtime.find(LibraryView::Folders.entry_id()).is_none());
    assert!(runtime.find(LibraryView::Albums.entry_id()).is_some());
    assert!(runtime.state.notice.is_none());
}

#[test]
fn a_server_with_folder_browsing_shows_the_entry() {
    let (mut runtime, _executor, _connector) = open(FakeLibrary::default());
    click(&mut runtime, LibraryView::Folders.entry_id());
    settle(&mut runtime);

    assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.extras.offers(ServerFeature::Folders))
    );
}

#[test]
fn opening_a_folder_shows_loading_until_the_reply_arrives() {
    let (mut runtime, executor, _connector) = open_folders(FakeLibrary::default());
    executor.hold(FOLDER_LOAD_TASK);
    click(&mut runtime, &folder_row_id(0));
    assert!(has_text(&runtime, LOADING_LABEL));
    assert_eq!(shown(&runtime), None);

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(!has_text(&runtime, LOADING_LABEL));
    assert_eq!(
        shown(&runtime).map(|(folders, _)| folders),
        Some(vec![ALBUM_DIRECTORY.to_owned()])
    );
}

#[test]
fn a_failed_and_an_empty_folder_show_their_own_states() {
    let (mut runtime, _executor, _connector) = open_folders(FakeLibrary::default());
    let Some((owner, request)) = runtime.state.browser().map(|browser| {
        let view = &browser.extras.folder_view;
        (browser.id, view.request)
    }) else {
        unreachable!("the test setup is available");
    };
    runtime.update(move |shell, _| {
        let _ = shell.finish_folder(
            owner,
            request,
            true,
            Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            }),
        );
    });
    settle(&mut runtime);
    assert!(has_text(&runtime, FAILED_LABEL));
    assert!(!has_text(&runtime, EMPTY_LABEL));
    assert!(!has_text(&runtime, LOADING_LABEL));
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.extras.offers(ServerFeature::Folders))
    );
    assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());

    let (mut runtime, _executor, _connector) = open_folders(FakeLibrary::default());
    let Some((owner, request)) = runtime.state.browser().map(|browser| {
        let view = &browser.extras.folder_view;
        (browser.id, view.request)
    }) else {
        unreachable!("the test setup is available");
    };
    runtime.update(move |shell, _| {
        let _ = shell.finish_folder(
            owner,
            request,
            true,
            Ok(FolderContents {
                folders: Vec::new(),
                tracks: Vec::new(),
            }),
        );
    });
    settle(&mut runtime);
    assert!(has_text(&runtime, EMPTY_LABEL));
    assert!(!has_text(&runtime, FAILED_LABEL));
    assert!(!has_text(&runtime, LOADING_LABEL));
}

#[test]
fn a_late_reply_from_another_folder_is_dropped() {
    let (mut runtime, executor, connector) = open_folders(FakeLibrary::default());
    let Some((owner, root_request)) = runtime.state.browser().map(|browser| {
        let view = &browser.extras.folder_view;
        (browser.id, view.request)
    }) else {
        unreachable!("the test setup is available");
    };
    let Some(root) = connector.library.folder_index().ok() else {
        unreachable!("the fixture root is available");
    };
    open_nested(&mut runtime, &executor);
    let nested = shown(&runtime);
    assert_eq!(
        nested.as_ref().map(|(folders, _)| folders.clone()),
        Some(vec![ALBUM_DIRECTORY.to_owned()])
    );

    runtime.update(move |shell, _| {
        let _ = shell.finish_folder(owner, root_request, true, Ok(root));
    });
    settle(&mut runtime);
    assert_eq!(shown(&runtime), nested);
}

#[test]
fn a_late_folder_reply_from_the_previous_server_is_dropped() {
    let (mut runtime, executor, connector) = open_folders(FakeLibrary::default());
    let Some((owner, request)) = runtime.state.browser().map(|browser| {
        let view = &browser.extras.folder_view;
        (browser.id, view.request)
    }) else {
        unreachable!("the test setup is available");
    };
    let Some(stale) = connector.library.folder_index().ok() else {
        unreachable!("the fixture root is available");
    };
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let Some(session) = connector.resume(server).ok() else {
        unreachable!("the fixture session is available");
    };

    runtime.update(move |shell, _| {
        open_session(
            shell,
            session,
            Page::Library(LibraryView::Folders),
            SystemTime::now(),
        );
    });
    let Some(current) = runtime
        .state
        .browser()
        .map(|browser| browser.extras.folder_view.request)
    else {
        unreachable!("the test setup is available");
    };
    let first = stale.clone();
    runtime.update(move |shell, _| {
        let _ = shell.finish_folder(owner, current, true, Ok(first));
    });
    runtime.update(move |shell, _| {
        let _ = shell.finish_folder(owner, request, true, Ok(stale));
    });
    settle(&mut runtime);
    assert_eq!(shown(&runtime), None);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| matches!(browser.extras.folder_view.state, FolderLoad::Loading))
    );

    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        shown(&runtime).map(|(folders, _)| folders),
        Some(vec![ARTIST_DIRECTORY.to_owned()])
    );
}

#[test]
fn scroll_is_restored_on_going_back() {
    let (mut runtime, _executor, _connector) = open_folders(FakeLibrary::default());
    runtime.set_viewport(SCROLL_VIEWPORT, 1.0);
    settle(&mut runtime);
    let Some(key) = runtime
        .state
        .browser()
        .and_then(|browser| browser.view_page(LibraryView::Folders))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    runtime.wheel(WHEEL_X, WHEEL_Y, WHEEL_DELTA);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    let saved = runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y);
    assert!(saved > 0.0, "the folder page scrolled");

    let Some(album) = AlbumId::try_from("album-0").ok() else {
        unreachable!("the fixture album id is valid");
    };
    runtime.update(move |shell, _| shell.open_album(album));
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_some())
    );

    click(&mut runtime, "title-bar-root");
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none())
    );
    assert_eq!(
        runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y),
        saved
    );
    runtime.frame(1.0);
    assert_eq!(
        runtime.scroll_offset_f64(&key).map_or(0.0, |(_, y)| y),
        saved
    );
}

#[test]
fn folder_sections_have_stable_keys() {
    let (mut runtime, executor, _connector) = open_folders(FakeLibrary::default());
    assert!(runtime.find(FOLDERS_SECTION_KEY).is_some());
    assert!(runtime.find(SONGS_SECTION_KEY).is_none());

    open_nested(&mut runtime, &executor);
    assert!(runtime.find(FOLDERS_SECTION_KEY).is_some());
    assert!(runtime.find(SONGS_SECTION_KEY).is_some());

    open_nested(&mut runtime, &executor);
    assert!(runtime.find(FOLDERS_SECTION_KEY).is_none());
    assert!(runtime.find(SONGS_SECTION_KEY).is_some());
}

#[test]
fn folder_songs_follow_the_player_mark() {
    let (mut runtime, executor, connector) = open_folders(FakeLibrary::default());
    open_nested(&mut runtime, &executor);
    click(&mut runtime, "folder-track-0");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let started = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => queue.current().map(|track| track.id.clone()),
            _ => None,
        });
    let Some(started) = started else {
        unreachable!("the folder row starts playback");
    };
    for event in [
        PlaybackEvent::TrackStarted(started),
        PlaybackEvent::StateChanged(PlaybackState::Playing),
    ] {
        connector.emit(event);
    }
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.find("playing-mark").is_some(),
        "the folder song is marked"
    );
    connector.emit(PlaybackEvent::QueueFinished);
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.find("playing-mark").is_none(),
        "the mark clears at the end of the queue"
    );
}
