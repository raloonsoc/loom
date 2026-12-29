use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{ContrastPreference, PlaybackEvent, PlaybackState, QueueMove, Settings, TrackId};
use rune::{Cx, El, Env, Haptic, ImpactStrength, KeyPlatform, Runtime, row};

use super::super::sheet::SheetScale;
use super::super::side_panel::{LYRICS_TAB_ID, UP_NEXT_TAB_ID};
use super::super::up_next::COVER_AREA;
use super::{default_tracks, deliver, last_command, other_tracks, play_first, text_present, tick};
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::keymap::{ADD_TO_QUEUE_KEYS, FOCUS_SEARCH_KEYS, shortcut_label};
use crate::shell::test_support::{border_color, click, pump, settle};
use crate::shell::{INITIAL_SIZE, Shell, Startup, app_with_view};
use crate::{ServerConnector, SettingsStore};

const SHUFFLED: [&str; 3] = ["album-0-track-3", "album-0-track-1", "album-0-track-4"];
const AFTER_THE_JUMP: [&str; 2] = ["album-0-track-1", "album-0-track-4"];
const NOW_PLAYING_HEADING: &str = "NOW PLAYING";
const NEXT_UP_HEADING: &str = "NEXT UP";
const NEXT_FROM_HEADING: &str = "NEXT FROM ALBUM ZERO";
const EMPTY_LABEL: &str = "Nothing else is queued";
const DURATION_LABEL: &str = "3:00";
const WITH_A_REPEAT: [&str; 3] = ["album-0-track-1", "album-0-track-3", "album-0-track-1"];
const DRAG_THRESHOLD: f32 = 10.0;
const LONG_QUEUE: usize = 60;
const ROW_NEAR_THE_BOTTOM_EDGE: &str = "up-next-row-11";
const SCROLL_FRAMES: u32 = 30;
const FRAME_SECONDS: f64 = 0.016;

fn panel_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let theme = shell.theme_for(cx);
    let scale = cx.env().scale;
    cx.foreground(theme.palette.text.into());
    let chrome = theme.palette.sheet_panel;
    row()
        .key("panel-root")
        .w_full()
        .h_full()
        .fill(theme.palette.page_background.into())
        .children(shell.render_side_panel(cx, &theme, SheetScale::usual(scale), false, chrome))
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

fn center(runtime: &Runtime<Shell>, key: &str) -> (f32, f32) {
    let Some(([x, y, w, h], _)) = runtime.presented(key) else {
        unreachable!("{key} is on screen");
    };
    (x + w * 0.5, y + h * 0.5)
}

fn start_drag(runtime: &mut Runtime<Shell>, from: usize) {
    let (x, y) = center(runtime, &format!("up-next-row-{from}"));
    runtime.pointer_move(x, y);
    runtime.pointer_down(x, y);
    runtime.pointer_move(x, y + DRAG_THRESHOLD);
    assert!(
        runtime.active_app_drag().is_some(),
        "the row started a payload drag"
    );
}

fn drop_on(runtime: &mut Runtime<Shell>, to: usize) {
    let (x, y) = center(runtime, &format!("up-next-row-{to}"));
    runtime.pointer_move(x, y);
    runtime.frame(0.0);
    runtime.pointer_up(x, y);
    settle(runtime);
}

fn moves(connector: &FakeConnector) -> Vec<QueueMove> {
    connector
        .player
        .commands()
        .into_iter()
        .filter_map(|command| match command {
            Command::MoveUpcoming(queue_move) => Some(queue_move),
            _ => None,
        })
        .collect()
}

fn queued_panel(upcoming: &[&str]) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let (mut runtime, executor, connector) = started_panel();
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            current: Some(track_id("album-0-track-0")),
            played: vec![track_id("album-0-track-4")],
            upcoming: upcoming.iter().map(|id| track_id(id)).collect(),
        }],
    );
    runtime.take_haptics();
    (runtime, executor, connector)
}

#[test]
fn dragging_a_row_asks_to_move_that_entry() {
    let (mut runtime, _executor, connector) = queued_panel(&SHUFFLED);

    start_drag(&mut runtime, 2);
    drop_on(&mut runtime, 0);

    assert_eq!(
        moves(&connector),
        [QueueMove {
            track: track_id(SHUFFLED[2]),
            played: 1,
            from: 2,
            to: 0,
        }]
    );
    assert_eq!(
        runtime.take_haptics(),
        [Haptic::Impact(ImpactStrength::Light)]
    );
}

#[test]
fn a_repeated_song_is_moved_by_its_place_in_the_queue() {
    let (mut runtime, _executor, connector) = queued_panel(&WITH_A_REPEAT);

    start_drag(&mut runtime, 2);
    drop_on(&mut runtime, 1);

    assert_eq!(
        moves(&connector),
        [QueueMove {
            track: track_id(WITH_A_REPEAT[2]),
            played: 1,
            from: 2,
            to: 1,
        }]
    );
}

#[test]
fn a_drop_after_the_queue_changed_under_the_drag_does_nothing() {
    let (mut runtime, executor, connector) = queued_panel(&SHUFFLED);

    start_drag(&mut runtime, 2);
    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![queue_changed(&AFTER_THE_JUMP)],
    );
    drop_on(&mut runtime, 0);

    assert_eq!(moves(&connector), []);
    assert_eq!(runtime.take_haptics(), []);
}

#[test]
fn a_row_dropped_in_its_own_place_neither_moves_nor_jumps() {
    let (mut runtime, _executor, connector) = queued_panel(&SHUFFLED);
    let before = connector.player.commands();

    start_drag(&mut runtime, 1);
    drop_on(&mut runtime, 1);

    assert_eq!(connector.player.commands(), before);
    assert_eq!(runtime.take_haptics(), []);
}

#[test]
fn the_server_gets_the_queue_in_its_new_order() {
    let (mut runtime, executor, connector) = queued_panel(&SHUFFLED);
    let reordered = [SHUFFLED[2], SHUFFLED[0], SHUFFLED[1]];

    deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::QueueChanged {
            current: Some(track_id("album-0-track-0")),
            played: vec![track_id("album-0-track-4")],
            upcoming: reordered.iter().map(|id| track_id(id)).collect(),
        }],
    );

    let saved = connector.library.queue_saves().pop();
    let upcoming: Vec<TrackId> = saved
        .iter()
        .flat_map(|saved| saved.tracks().iter().skip(saved.current() + 1))
        .map(|track| track.id.clone())
        .collect();
    assert_eq!(upcoming, reordered.map(track_id));
}

#[test]
fn holding_a_dragged_row_at_the_edge_scrolls_the_queue() {
    let upcoming: Vec<&str> = WITH_A_REPEAT
        .iter()
        .copied()
        .cycle()
        .take(LONG_QUEUE)
        .collect();
    let (mut runtime, _executor, _connector) = queued_panel(&upcoming);
    let (x, before) = center(&runtime, "up-next-row-3");

    let Some(([_, edge, _, _], _)) = runtime.presented(ROW_NEAR_THE_BOTTOM_EDGE) else {
        unreachable!("{ROW_NEAR_THE_BOTTOM_EDGE} is on screen");
    };

    start_drag(&mut runtime, 0);
    runtime.pointer_move(x, edge);
    for _ in 0..SCROLL_FRAMES {
        runtime.frame(FRAME_SECONDS);
    }

    let scrolled = runtime
        .presented("up-next-row-3")
        .is_none_or(|([_, y, _, height], _)| y + height * 0.5 < before);
    assert!(scrolled, "the list scrolled under the pointer");
}

#[test]
fn the_open_tab_has_a_border_only_with_increased_contrast() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let (mut runtime, _executor, _connector) = started_panel();
        runtime.update(move |shell, _| shell.settings.contrast = contrast);
        settle(&mut runtime);

        assert_eq!(
            border_color(&runtime, UP_NEXT_TAB_ID).is_some(),
            contrast == ContrastPreference::Increased
        );
        assert_eq!(border_color(&runtime, LYRICS_TAB_ID), None);
    }
}
