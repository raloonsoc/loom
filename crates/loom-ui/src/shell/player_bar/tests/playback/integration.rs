use std::sync::Arc;
use std::time::Duration;

use loom_domain::{ModeMemory, PlaybackEvent, PlaybackState, Settings, ShuffleMode, StartView};
use rune::{Cx, El, Env, col, el};

use super::super::super::COVER_AREA;
use super::super::{default_tracks, play_first, player, runtime_with, tick};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::test_support::{pump, record_view, reset_view_renders, settle, view_renders};
use crate::shell::title_bar::window_frame::WindowFrame;
use crate::shell::{INITIAL_SIZE, Shell, Startup, TableHeight, TrackTable, app_with_view};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const GRID_HEIGHT: f32 = 480.0;
const TABLE_ID: &str = "repro-table";
const TABLE_HEIGHT: f32 = 260.0;

thread_local! {
    static TABLE: std::cell::RefCell<Option<TrackTable>> =
        const { std::cell::RefCell::new(None) };
}

fn table_and_grid_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    record_view();
    let theme = shell.theme_for(cx);
    let scale = cx.env().scale;
    TABLE.with_borrow_mut(|table| {
        if let Some(table) = table.as_mut() {
            table.set_now_playing(shell.now_playing());
        }
    });
    let table = TABLE.with_borrow(|table| table.as_ref().map(|table| table.render(cx, &theme)));
    col()
        .size(INITIAL_SIZE.0, INITIAL_SIZE.1)
        .child(
            el().w_full()
                .h(GRID_HEIGHT)
                .child(crate::shell::library::render(
                    shell,
                    cx,
                    &theme,
                    &shell.ambience.dress(shell, &theme, true),
                    scale,
                    crate::shell::immersive::Immersion::default(),
                    WindowFrame::current(),
                )),
        )
        .child(el().w_full().h(TABLE_HEIGHT).children(table))
}

fn table_and_grid_runtime() -> (
    rune::Runtime<Shell>,
    Arc<ManualExecutor>,
    Arc<FakeConnector>,
) {
    let mut table = TrackTable::new(TABLE_ID, TableHeight::Fill);
    table.set_tracks(default_tracks());
    TABLE.set(Some(table));
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_view(
        Startup {
            saved_server: Some(server),
            settings: Settings {
                start_view: StartView::Albums,
                ..Settings::default()
            },
            output_device: None,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        Arc::clone(&store) as Arc<dyn SettingsStore>,
        Arc::clone(&executor) as Arc<dyn Executor>,
        table_and_grid_view,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

#[test]
fn the_bar_cover_uses_the_shared_cover_area() -> TestResult {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_track_covers()));
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let mut tracks = default_tracks();
    let Some(first) = tracks.first_mut() else {
        unreachable!("the fixture album has a track");
    };
    let first_id = first.id.clone();
    let cover = FakeLibrary::track_cover(&first_id)?;
    first.cover_art = Some(cover.clone());
    if let Some(second) = tracks.get_mut(1) {
        second.cover_art = None;
    }
    let second_id = tracks.get(1).map(|track| track.id.clone());
    runtime.update(|shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(first_id.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    let browser = runtime.state.browser();
    let Some(browser) = browser else {
        unreachable!("the browser is open");
    };
    assert!(browser.covers.shows(COVER_AREA));
    assert!(browser.covers.shows_cover(COVER_AREA, &cover));
    assert!(browser.covers.image(&cover).is_some());

    let Some(second_id) = second_id else {
        unreachable!("the fixture album has a second track");
    };
    connector.emit(PlaybackEvent::TrackStarted(second_id));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| !browser.covers.shows(COVER_AREA))
    );

    connector.emit(PlaybackEvent::TrackStarted(first_id));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows_cover(COVER_AREA, &cover))
    );

    connector.emit(PlaybackEvent::QueueFinished);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| !browser.covers.shows(COVER_AREA))
    );
    Ok(())
}

#[test]
fn shuffle_tracks_remembers_the_mode_when_modes_are_remembered() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let settings = Settings {
        mode_memory: ModeMemory::Remember,
        ..Settings::default()
    };
    let (mut runtime, executor) = runtime_with(&connector, &store, settings, None);
    runtime.update(|shell, _| shell.shuffle_tracks(default_tracks()));
    pump(&mut runtime, &executor);
    runtime.frame(0.0);
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.shuffle, ShuffleMode::On);
    let Some(saved) = store.saved() else {
        unreachable!("the shuffle mode was saved");
    };
    assert_eq!(saved.shuffle, ShuffleMode::On);
}

#[test]
fn progress_does_not_rebuild_with_a_table_and_a_grid_on_screen() {
    let (mut runtime, executor, connector) = table_and_grid_runtime();
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    assert!(
        runtime.presented("album-0").is_some(),
        "the grid is on screen"
    );
    assert!(
        runtime.presented(TABLE_ID).is_some(),
        "the table is on screen"
    );
    for position in 0..1_000 {
        connector.emit(PlaybackEvent::Progress {
            position: Duration::from_millis(position * 42),
        });
    }
    reset_view_renders();
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    assert_eq!(view_renders(), 0);
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.position, Duration::from_millis(999 * 42));
}
