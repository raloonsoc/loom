use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState, Settings, TrackId};
use rune::{Cx, El, Env, KeyPlatform, Runtime, row};

use super::super::side_panel::{LYRICS_TAB_ID, UP_NEXT_TAB_ID};
use super::super::up_next::COVER_AREA;
use super::{default_tracks, deliver, last_command, other_tracks, play_first, text_present, tick};
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::keymap::{ADD_TO_QUEUE_KEYS, FOCUS_SEARCH_KEYS, shortcut_label};
use crate::shell::test_support::{click, pump, settle};
use crate::shell::{INITIAL_SIZE, Shell, Startup, app_with_view};
use crate::{ServerConnector, SettingsStore};

const SHUFFLED: [&str; 3] = ["album-0-track-3", "album-0-track-1", "album-0-track-4"];
const AFTER_THE_JUMP: [&str; 2] = ["album-0-track-1", "album-0-track-4"];
const NOW_PLAYING_HEADING: &str = "NOW PLAYING";
const NEXT_UP_HEADING: &str = "NEXT UP";
const NEXT_FROM_HEADING: &str = "NEXT FROM ALBUM ZERO";
const EMPTY_LABEL: &str = "Nothing else is queued";
const DURATION_LABEL: &str = "3:00";

fn panel_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let theme = shell.active_theme(cx.system_dark());
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    let chrome = theme.palette.sheet_panel;
    row()
        .key("panel-root")
        .w_full()
        .h_full()
        .fill(theme.palette.page_background.into())
        .children(shell.render_side_panel(cx, &theme, scale, false, chrome))
}

fn panel_runtime(
    library: FakeLibrary,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let connector = Arc::new(FakeConnector::with_library(library));
    let executor = Arc::new(ManualExecutor::new());
    let store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let app = app_with_view(
        Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        store,
        Arc::clone(&executor) as Arc<dyn Executor>,
        panel_view,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn track_id(id: &str) -> TrackId {
    let Ok(track) = TrackId::try_from(id) else {
        unreachable!("the fixture track id is valid");
    };
    track
}

fn queue_changed(ids: &[&str]) -> PlaybackEvent {
    PlaybackEvent::QueueChanged {
        current: None,
        played: Vec::new(),
        upcoming: ids.iter().map(|id| track_id(id)).collect(),
    }
}

fn started_panel() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let (mut runtime, executor, connector) = panel_runtime(FakeLibrary::default());
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

fn empty_hint() -> String {
    format!(
        "Queue songs from anywhere: press {} to search, then {} to add the selected result.",
        shortcut_label(FOCUS_SEARCH_KEYS),
        shortcut_label(ADD_TO_QUEUE_KEYS),
    )
}

#[test]
fn the_panel_shows_the_current_track_and_an_empty_hint() {
    let (runtime, _executor, _connector) = started_panel();

    assert!(text_present(&runtime, NOW_PLAYING_HEADING));
    assert!(text_present(&runtime, "Track 0"));
    assert!(text_present(&runtime, NEXT_UP_HEADING));
    assert!(text_present(&runtime, EMPTY_LABEL));
    assert!(text_present(&runtime, &empty_hint()));
    assert!(runtime.find("playing-mark").is_some());
    assert!(runtime.presented("up-next-row-0").is_none());
}

#[test]
fn up_next_follows_the_engine_queue_order() {
    let (mut runtime, executor, connector) = started_panel();

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![queue_changed(&SHUFFLED)],
    );
    assert!(runtime.presented("up-next-row-0").is_some());
    assert!(text_present(&runtime, "Track 3"));
    assert!(text_present(&runtime, DURATION_LABEL));
    click(&mut runtime, "up-next-row-0");
    assert_eq!(
        last_command(&connector),
        Some(Command::JumpTo(track_id(SHUFFLED[0])))
    );

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackStarted(track_id(SHUFFLED[0])),
            queue_changed(&AFTER_THE_JUMP),
        ],
    );
    click(&mut runtime, "up-next-row-0");
    assert_eq!(
        last_command(&connector),
        Some(Command::JumpTo(track_id(AFTER_THE_JUMP[0])))
    );
}

#[test]
fn next_from_names_a_single_album_until_another_album_follows() {
    let (mut runtime, executor, connector) = started_panel();
    let mut tracks = default_tracks();
    for track in &mut tracks {
        track.album = Some("Album Zero".to_owned());
    }
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![
            PlaybackEvent::TrackStarted(track_id("album-0-track-0")),
            PlaybackEvent::StateChanged(PlaybackState::Playing),
            queue_changed(&["album-0-track-1"]),
        ],
    );
    assert!(text_present(&runtime, NEXT_FROM_HEADING));

    let others = other_tracks();
    let Some(other) = others.first().map(|track| track.id.as_ref().to_owned()) else {
        unreachable!("the other album has a track");
    };
    runtime.update(move |shell, _| shell.play_next(others));
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![queue_changed(&[other.as_str()])],
    );

    assert!(text_present(&runtime, NEXT_UP_HEADING));
    assert!(!text_present(&runtime, NEXT_FROM_HEADING));
}

#[test]
fn up_next_tracks_its_visible_covers_in_its_own_area() {
    let (mut runtime, executor, connector) = panel_runtime(FakeLibrary::with_track_covers());
    let mut tracks = default_tracks();
    let mut covers = Vec::new();
    for track in &mut tracks {
        let Some(cover) = FakeLibrary::track_cover(&track.id).ok() else {
            unreachable!("the fixture track cover id is valid");
        };
        track.cover_art = Some(cover.clone());
        covers.push(cover);
    }
    let Some(first) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a track");
    };
    let Some(upcoming) = tracks.get(1).map(|track| track.id.clone()) else {
        unreachable!("the fixture album has a second track");
    };
    let Some(upcoming_cover) = covers.get(1).cloned() else {
        unreachable!("the fixture album has a second cover");
    };
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(first.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            current: Some(first),
            played: Vec::new(),
            upcoming: vec![upcoming],
        }],
    );

    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(COVER_AREA)),
        "the up next list owns its cover area"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| { browser.covers.shows_cover(COVER_AREA, &upcoming_cover) }),
        "the visible row cover is shown in the area"
    );

    click(&mut runtime, LYRICS_TAB_ID);
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| !browser.covers.shows(COVER_AREA)),
        "leaving up next releases the area"
    );
}

#[test]
fn the_tabs_switch_between_up_next_and_lyrics() {
    let (mut runtime, executor, connector) = started_panel();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![queue_changed(&SHUFFLED)],
    );
    assert!(runtime.presented("up-next-row-0").is_some());

    click(&mut runtime, LYRICS_TAB_ID);
    settle(&mut runtime);
    assert!(runtime.presented("up-next-row-0").is_none());
    assert!(runtime.presented(UP_NEXT_TAB_ID).is_some());

    click(&mut runtime, UP_NEXT_TAB_ID);
    settle(&mut runtime);
    assert!(runtime.presented("up-next-row-0").is_some());
}
