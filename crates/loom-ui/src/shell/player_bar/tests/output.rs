use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{
    AudioCodec, BitDepth, DecodedFormat, Hertz, OutputDeviceId, PlaybackEvent, Settings, TrackId,
};
use rune::{Cx, El, Env, Runtime, col};

use super::super::format_badge::FORMAT_BADGE_KEY;
use super::super::output_picker::{
    FAILED_LABEL, LOADING_LABEL, OUTPUT_CHIP_KEY, OUTPUT_MENU_KEY, OUTPUT_OPTION_PREFIX,
    OUTPUT_TASK,
};
use super::super::sheet::SheetScale;
use super::{FIRST_TRACK, play_first, player, text_present, tick};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings, OUTPUT_DEVICES, output_device, saved_server};
use crate::shell::test_support::pump;
use crate::shell::{INITIAL_SIZE, Shell, Startup, app_with_view};

const SPEAKERS: usize = 0;
const HEADPHONES: usize = 1;
const FULL_NAME_OPTION_WIDTH: f32 = 160.0;
const OUTSIDE_X: f32 = 1000.0;
const OUTSIDE_Y: f32 = 700.0;

fn overlay_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let theme = shell.active_theme(cx.system_dark());
    let scale = cx.env().scale;
    col()
        .key("overlay-root")
        .w_full()
        .h_full()
        .children(shell.render_playback_output(&theme, SheetScale::usual(scale)))
        .children(shell.render_playback_format(&theme, SheetScale::usual(scale), false))
        .children(shell.render_playback_output_menu(&theme, scale))
}

fn overlay_runtime(
    store: &Arc<MemorySettings>,
    settings: Settings,
    output_device: Option<OutputDeviceId>,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let connector = Arc::new(FakeConnector::default());
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_view(
        Startup {
            saved_server: Some(server),
            settings,
            output_device,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn ServerConnector>,
        Arc::clone(store) as Arc<dyn SettingsStore>,
        Arc::clone(&executor) as Arc<dyn Executor>,
        overlay_view,
    );
    let mut runtime = app.headless_runtime(INITIAL_SIZE, Env::default());
    runtime.set_key_platform(rune::KeyPlatform::Mac);
    pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);
    play_first(
        &mut runtime,
        &connector,
        loom_domain::PlaybackState::Playing,
    );
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector)
}

fn option_key(index: usize) -> String {
    format!("{OUTPUT_OPTION_PREFIX}-{index}")
}

fn press(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, key: &str) {
    assert!(runtime.try_click(key).is_ok(), "{key} is clickable");
    runtime.frame(0.0);
    pump(runtime, executor);
    runtime.frame(0.0);
}

fn refresh(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    runtime.update(|shell, _| shell.refresh_playback_outputs());
    pump(runtime, executor);
    runtime.frame(0.0);
}

#[test]
fn the_chip_names_the_default_output_device() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    refresh(&mut runtime, &executor);

    assert!(runtime.presented(OUTPUT_CHIP_KEY).is_some());
    assert_eq!(runtime.state.playback_output_label(), Some("Desk speakers"));
}

#[test]
fn the_output_button_shows_only_its_icon_and_names_the_device_for_help_and_accessibility() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    refresh(&mut runtime, &executor);

    let Some(([_, _, width, height], _)) = runtime.presented(OUTPUT_CHIP_KEY) else {
        unreachable!("the output button is drawn");
    };
    assert!((width - height).abs() < f32::EPSILON, "{width}x{height}");
    assert!(!text_present(&runtime, "Desk speakers"));
    let button = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(OUTPUT_CHIP_KEY));
    let Some(button) = button else {
        unreachable!("the output button is drawn");
    };
    assert_eq!(button.label.as_deref(), Some("Desk speakers"));
    assert_eq!(button.help.as_deref(), Some("Desk speakers"));
}

#[test]
fn the_chip_opens_one_option_per_device() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);

    assert!(runtime.presented(OUTPUT_MENU_KEY).is_some());
    for index in 0..OUTPUT_DEVICES.len() {
        assert!(
            runtime.presented(&option_key(index)).is_some(),
            "output option {index} is shown"
        );
    }
    assert!(
        runtime
            .presented(&option_key(OUTPUT_DEVICES.len()))
            .is_none()
    );
}

#[test]
fn the_output_options_share_one_panel_and_one_width() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);

    let (Some((speakers, _)), Some((headphones, _))) = (
        runtime.presented(&option_key(SPEAKERS)),
        runtime.presented(&option_key(HEADPHONES)),
    ) else {
        unreachable!("both outputs are listed");
    };
    let [left, top, width, height] = speakers;
    let [other_left, other_top, other_width, _] = headphones;
    assert!((left - other_left).abs() < f32::EPSILON);
    assert!((width - other_width).abs() < f32::EPSILON);
    assert!(width > FULL_NAME_OPTION_WIDTH, "names are cut at {width}");
    assert!((top + height - other_top).abs() < f32::EPSILON);
}

#[test]
fn choosing_a_device_switches_playback_and_remembers_it() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, connector) = overlay_runtime(&store, Settings::default(), None);
    let Some(headphones) = output_device(HEADPHONES) else {
        unreachable!("the fixture headphones exist");
    };

    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);
    press(&mut runtime, &executor, &option_key(HEADPHONES));

    assert_eq!(
        connector.player.commands().last(),
        Some(&Command::SetOutputDevice(Some(headphones.id.clone())))
    );
    assert_eq!(store.saved_output_device(), Some(headphones.id));
    assert_eq!(
        runtime.state.playback_output_label(),
        Some("Studio headphones")
    );
    assert!(runtime.presented(OUTPUT_MENU_KEY).is_none());
}

#[test]
fn choosing_the_playing_device_changes_nothing() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, connector) = overlay_runtime(&store, Settings::default(), None);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);
    let before = connector.player.commands().len();

    press(&mut runtime, &executor, &option_key(SPEAKERS));

    assert_eq!(connector.player.commands().len(), before);
    assert_eq!(store.saved_output_device(), None);
}

#[test]
fn the_remembered_device_is_used_when_the_library_opens() {
    let store = Arc::new(MemorySettings::default());
    let Some(headphones) = output_device(HEADPHONES) else {
        unreachable!("the fixture headphones exist");
    };
    assert!(
        store.save_output_device(Some(&headphones.id)).is_ok(),
        "the memory store accepts the device"
    );
    let (mut runtime, executor, connector) =
        overlay_runtime(&store, Settings::default(), Some(headphones.id.clone()));
    assert!(
        connector
            .player
            .commands()
            .contains(&Command::SetOutputDevice(Some(headphones.id)))
    );
    refresh(&mut runtime, &executor);
    assert_eq!(
        runtime.state.playback_output_label(),
        Some("Studio headphones")
    );
}

#[test]
fn a_loading_listing_shows_the_loading_label_until_the_devices_arrive() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    executor.hold(OUTPUT_TASK);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);
    assert!(text_present(&runtime, LOADING_LABEL));
    assert!(runtime.presented(&option_key(0)).is_none());

    executor.release();
    runtime.frame(0.0);
    assert!(runtime.presented(&option_key(0)).is_some());
}

#[test]
fn a_refused_listing_shows_the_failure_label() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    executor.refuse(OUTPUT_TASK);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);

    assert!(text_present(&runtime, FAILED_LABEL));
    assert!(runtime.presented(&option_key(0)).is_none());
}

#[test]
fn clicking_outside_closes_the_output_menu() {
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, _) = overlay_runtime(&store, Settings::default(), None);
    press(&mut runtime, &executor, OUTPUT_CHIP_KEY);
    assert!(runtime.presented(OUTPUT_MENU_KEY).is_some());

    runtime.pointer_down(OUTSIDE_X, OUTSIDE_Y);
    runtime.pointer_up(OUTSIDE_X, OUTSIDE_Y);
    runtime.frame(0.0);

    assert!(runtime.presented(OUTPUT_MENU_KEY).is_none());
}

#[test]
fn the_format_badge_shows_the_stream_the_engine_decodes() -> Result<(), Box<dyn std::error::Error>>
{
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor, connector) = overlay_runtime(&store, Settings::default(), None);
    let track = TrackId::try_from(FIRST_TRACK)?;
    assert!(runtime.presented(FORMAT_BADGE_KEY).is_none());

    connector.emit(PlaybackEvent::StreamFormat {
        track,
        format: DecodedFormat {
            codec: Some(AudioCodec::Flac),
            sample_rate: Some(Hertz::try_from(44_100)?),
            bit_depth: Some(BitDepth::try_from(16)?),
            surround: None,
        },
    });
    tick(&mut runtime, &executor);
    runtime.frame(0.0);

    assert!(runtime.presented(FORMAT_BADGE_KEY).is_some());
    assert!(text_present(&runtime, "FLAC · 16-bit · 44.1 kHz"));
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(
        player.current().map(|track| &track.id),
        Some(&TrackId::try_from(FIRST_TRACK)?)
    );
    Ok(())
}
