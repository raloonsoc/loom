use std::sync::Arc;

use loom_domain::{
    ArtistCredits, ArtistId, CreditedArtist, PlaybackEvent, PlaybackState, Settings, SidebarMode,
};
use rune::{Cx, El, Env, Runtime, ScrollSpec, col, el};

use super::super::view::{
    BAR_KEY, EXPAND_KEY, NEXT_KEY, PREVIOUS_KEY, REPEAT_KEY, SHUFFLE_KEY, TOGGLE_KEY,
};
use super::{default_tracks, element_label, play_first, runtime_with, tick};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings, saved_server};
use crate::shell::chrome::{EDGE_GAP, page_left};
use crate::shell::test_support::{click, pump, reset_view_renders, settle, view_renders};
use crate::shell::{INITIAL_SIZE, Shell, Startup, app_with_view};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const UNDER_VIEWPORT_HEIGHT: f32 = 2_000.0;
const WHEEL_STEP: f32 = -120.0;
const BAR_EDGE_INSET: f32 = 2.0;
const OUTSIDE_X: f32 = 10.0;
const OUTSIDE_Y: f32 = 10.0;

#[test]
fn the_bar_is_hidden_until_a_track_starts() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    runtime.frame(0.0);
    assert!(runtime.presented(BAR_KEY).is_none());

    play_first(&mut runtime, &connector, PlaybackState::Stopped);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    assert!(runtime.presented(BAR_KEY).is_some());
}

#[test]
fn the_bar_fits_within_its_area_with_and_without_the_status_pill() {
    let (mut runtime, executor, connector) = super::started();
    let Some(([x, _, width, _], _)) = runtime.presented(BAR_KEY) else {
        unreachable!("the player bar is visible");
    };
    let content_width = INITIAL_SIZE.0 - page_left(SidebarMode::Expanded);
    let expected_width = content_width - EDGE_GAP;
    assert!(
        (width - expected_width).abs() < 1.0,
        "bar without pill: x={x} width={width}, expected {expected_width}"
    );

    super::deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StreamHealthChanged(
            loom_domain::StreamHealth::Buffering,
        )],
    );
    let Some(([pill_x, _, pill_width, _], _)) = runtime.presented(BAR_KEY) else {
        unreachable!("the player bar is visible with status pill");
    };
    assert!(
        (pill_width - expected_width).abs() < 1.0,
        "bar with pill: x={pill_x} width={pill_width}, expected {expected_width}"
    );
}

#[test]
fn transport_controls_match_the_engine_state_and_send_commands() {
    let (mut runtime, executor, connector) = super::started();
    assert_eq!(
        element_label(&runtime, TOGGLE_KEY).as_deref(),
        Some("Pause")
    );

    click(&mut runtime, NEXT_KEY);
    assert_eq!(
        super::last_command(&connector),
        Some(loom_audio::Command::Next)
    );
    click(&mut runtime, PREVIOUS_KEY);
    assert_eq!(
        super::last_command(&connector),
        Some(loom_audio::Command::Previous)
    );
    click(&mut runtime, TOGGLE_KEY);
    assert_eq!(
        super::last_command(&connector),
        Some(loom_audio::Command::Pause)
    );

    super::deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Loading)],
    );
    assert_eq!(
        element_label(&runtime, TOGGLE_KEY).as_deref(),
        Some("Pause")
    );
    super::deliver(
        &mut runtime,
        &executor,
        &connector,
        vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
    );
    assert_eq!(element_label(&runtime, TOGGLE_KEY).as_deref(), Some("Play"));
    click(&mut runtime, TOGGLE_KEY);
    assert_eq!(
        super::last_command(&connector),
        Some(loom_audio::Command::Resume)
    );
}

#[test]
fn playback_controls_are_not_tab_stops() {
    let (runtime, _, _) = super::started();
    for key in [
        SHUFFLE_KEY,
        PREVIOUS_KEY,
        TOGGLE_KEY,
        NEXT_KEY,
        REPEAT_KEY,
        EXPAND_KEY,
    ] {
        let control = runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key));
        let Some(control) = control else {
            unreachable!("the {key} control is drawn");
        };
        assert!(!control.focusable, "the {key} control is not a Tab stop");
    }
}

#[test]
fn shuffle_and_repeat_controls_change_the_modes() {
    let (mut runtime, _, connector) = super::started();
    click(&mut runtime, SHUFFLE_KEY);
    assert!(matches!(
        super::last_command(&connector),
        Some(loom_audio::Command::EnableShuffle(_))
    ));
    click(&mut runtime, SHUFFLE_KEY);
    assert_eq!(
        super::last_command(&connector),
        Some(loom_audio::Command::DisableShuffle)
    );

    let mut sent = Vec::new();
    for _ in 0..3 {
        click(&mut runtime, REPEAT_KEY);
        sent.extend(super::last_command(&connector));
    }
    assert_eq!(
        sent,
        [
            loom_domain::RepeatMode::All,
            loom_domain::RepeatMode::One,
            loom_domain::RepeatMode::Off
        ]
        .map(loom_audio::Command::SetRepeat)
    );
}

#[test]
fn artist_links_open_the_artist_page_and_are_not_tab_stops() -> TestResult {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    let mut tracks = default_tracks();
    let Some(track) = tracks.first_mut() else {
        unreachable!("the fixture album has a track");
    };
    let artist = ArtistId::try_from("artist-0")?;
    track.artists = ArtistCredits::new(
        Some("Artist 0".to_owned()),
        vec![CreditedArtist {
            id: Some(artist.clone()),
            name: "Artist 0".to_owned(),
        }],
    );
    let track_id = track.id.clone();
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track_id));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    let links: Vec<_> = runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some("player-artist-link-0"))
        .collect();
    assert!(!links.is_empty(), "the artist link is drawn");
    assert!(
        links.iter().all(|link| !link.focusable),
        "the artist link is not a Tab stop"
    );
    let Some(([x, y, width, height], _)) = runtime.presented("player-artist-link-0") else {
        unreachable!("the artist link is presented");
    };
    reset_view_renders();
    runtime.pointer_move(x + width / 2.0, y + height / 2.0);
    runtime.frame(0.0);
    assert_eq!(
        view_renders(),
        0,
        "hovering an artist link does not rebuild"
    );
    runtime.pointer_move(0.0, 0.0);
    runtime.frame(0.0);
    assert_eq!(view_renders(), 0, "leaving an artist link does not rebuild");
    click(&mut runtime, "player-artist-link-0");
    let opened = runtime
        .state
        .browser()
        .and_then(|browser| browser.artist.as_ref())
        .map(|page| page.artist.clone());
    assert_eq!(opened, Some(artist));
    Ok(())
}

fn blocking_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let theme = shell.theme_for(cx);
    let scale = cx.env().scale;
    let mut root = col()
        .key("blocking-root")
        .w_full()
        .h_full()
        .fill(theme.palette.page_background.into())
        .child(
            col()
                .key("under-scroll")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .scroll(ScrollSpec::default())
                .child(
                    col()
                        .w_full()
                        .h(UNDER_VIEWPORT_HEIGHT)
                        .fill(theme.palette.surface.into()),
                ),
        )
        .child(
            el().key("under-press")
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .wheel_passes_below()
                .on_press(|shell: &mut Shell, _: &mut rune::Tx| shell.show_notice("under")),
        );
    if let Some(bar) = shell
        .browser()
        .and_then(|browser| super::super::render(browser, cx, shell.page_width(cx), &theme, scale))
    {
        root = root.child(bar);
    }
    root
}

fn blocking_runtime() -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let connector = Arc::new(FakeConnector::default());
    let executor = Arc::new(ManualExecutor::new());
    let store = Arc::new(MemorySettings::default());
    let app = app_with_view(
        Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        store as Arc<dyn SettingsStore>,
        Arc::clone(&executor) as Arc<dyn Executor>,
        blocking_view,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(rune::KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

#[test]
fn the_bar_blocks_clicks_and_lets_the_wheel_scroll_beneath() {
    let (mut runtime, _executor, _connector) = blocking_runtime();
    let Some(([x, y, width, height], _)) = runtime.presented(BAR_KEY) else {
        unreachable!("the bar is presented");
    };
    let inside = (x + BAR_EDGE_INSET, y + height / 2.0);
    runtime.pointer_down(inside.0, inside.1);
    runtime.pointer_up(inside.0, inside.1);
    runtime.frame(0.0);
    assert!(runtime.state.notice.is_none(), "the bar takes the click");

    runtime.pointer_down(OUTSIDE_X, OUTSIDE_Y);
    runtime.pointer_up(OUTSIDE_X, OUTSIDE_Y);
    runtime.frame(0.0);
    assert!(
        runtime.state.notice.is_some(),
        "the layer below takes the click"
    );

    runtime.wheel(x + width / 2.0, y + height / 2.0, WHEEL_STEP);
    runtime.frame(0.1);
    runtime.frame(0.1);
    let scrolled = runtime
        .scroll_offset_f64("under-scroll")
        .is_some_and(|(_, offset)| offset > 0.0);
    assert!(scrolled, "the wheel over the bar scrolls the page below");
}
