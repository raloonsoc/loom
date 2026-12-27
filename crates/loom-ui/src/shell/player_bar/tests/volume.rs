use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    Bitrate, ModeMemory, Normalization, NormalizationMode, PlaybackState, RepeatMode, Settings,
    ShuffleMode, StreamFormat, StreamQuality, Volume,
};
use rune::{Haptic, ImpactStrength, Key, Mods, Runtime};

use super::super::view::{REPEAT_KEY, SHUFFLE_KEY, VOLUME_KEY};
use super::super::volume::{MAX_VOLUME_PERCENT, VOLUME_SAVE_DELAY};
use super::{last_command, play_first, player, press, runtime_with, tick};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, MemorySettings};
use crate::shell::Shell;
use crate::shell::test_support::{click, pump, reset_view_renders, view_renders};

const QUIETER: u8 = 95;
const QUIETEST: u8 = 90;
const HALFWAY: f32 = 0.5;
const HALF_VOLUME: u8 = 50;
const PAST_START: f32 = -0.2;
const FURTHER_PAST_START: f32 = -0.4;
const PAST_END: f32 = 1.2;
const FURTHER_PAST_END: f32 = 1.4;
const HAPTIC_GAP: f64 = 0.05;

fn started_with(
    settings: Settings,
) -> (
    Runtime<Shell>,
    Arc<ManualExecutor>,
    Arc<FakeConnector>,
    Arc<MemorySettings>,
) {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, settings, None);
    play_first(&mut runtime, &connector, PlaybackState::Playing);
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    (runtime, executor, connector, store)
}

fn volume_of(percent: u8) -> Volume {
    let Ok(volume) = Volume::try_from(percent) else {
        unreachable!("the fixture volume is in range");
    };
    volume
}

fn saved_volume(store: &MemorySettings) -> Option<u8> {
    store.saved().map(|settings| settings.volume.percent())
}

fn settle(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    pump(runtime, executor);
    runtime.frame(0.0);
}

#[test]
fn volume_keys_do_not_rebuild_the_window() {
    let (mut runtime, _, connector, _) = started_with(Settings::default());
    reset_view_renders();
    press(&mut runtime, Key::Down, Mods::CMD);
    press(&mut runtime, Key::Up, Mods::CMD);
    let muted = Mods {
        shift: true,
        ..Mods::CMD
    };
    press(&mut runtime, Key::Text("m".into()), muted);
    assert_eq!(view_renders(), 0);
    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(Volume::MUTED))
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.volume_level.get(), 0.0);
    assert_eq!(current.volume_fraction.get(), 0.0);
}

#[test]
fn dragging_the_volume_slider_does_not_rebuild_the_window() {
    let (mut runtime, _, connector, _) = started_with(Settings::default());
    runtime.frame(0.0);
    let Some(([x, y, width, height], _)) = runtime.presented(VOLUME_KEY) else {
        unreachable!("the volume slider is visible");
    };
    let y = y + height / 2.0;
    reset_view_renders();
    runtime.pointer_down(x + width * 0.2, y);
    runtime.frame(0.0);
    runtime.pointer_move(x + width * HALFWAY, y);
    runtime.frame(0.0);
    runtime.pointer_up(x + width * HALFWAY, y);
    runtime.frame(0.0);
    assert_eq!(view_renders(), 0);
    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(volume_of(HALF_VOLUME)))
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(
        current.volume_level.get(),
        f32::from(volume_of(HALF_VOLUME).percent())
    );
    assert!((current.volume_fraction.get() - 0.5).abs() < 0.001);
    let Some(([x, _, width, _], _)) = runtime.presented(VOLUME_KEY) else {
        unreachable!("the volume slider is visible");
    };
    let Some(([fill_x, _, fill_width, _], _)) = runtime.presented("player-volume/line-fill") else {
        unreachable!("the volume fill is visible");
    };
    let expected =
        width * f32::from(volume_of(HALF_VOLUME).percent()) / f32::from(MAX_VOLUME_PERCENT);
    assert!(
        (fill_width - expected).abs() <= 0.5,
        "fill {fill_width} vs {expected}"
    );
    assert!((fill_x - x).abs() <= 0.5);
}

#[test]
fn volume_keys_save_once_the_presses_settle() {
    let (mut runtime, executor, connector, store) = started_with(Settings::default());
    for _ in 0..3 {
        press(&mut runtime, Key::Down, Mods::CMD);
    }
    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(volume_of(85)))
    );
    assert_eq!(saved_volume(&store), None);

    executor.advance(VOLUME_SAVE_DELAY.saturating_sub(Duration::from_millis(1)));
    settle(&mut runtime, &executor);
    assert_eq!(saved_volume(&store), None);

    executor.advance(Duration::from_millis(1));
    settle(&mut runtime, &executor);
    assert_eq!(saved_volume(&store), Some(85));
}

#[test]
fn unmuting_restores_the_previous_volume() {
    let (mut runtime, _, connector, store) = started_with(Settings::default());
    let muted = Mods {
        shift: true,
        ..Mods::CMD
    };
    press(&mut runtime, Key::Down, Mods::CMD);
    press(&mut runtime, Key::Down, Mods::CMD);
    press(&mut runtime, Key::Text("m".into()), muted);
    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(Volume::MUTED))
    );
    press(&mut runtime, Key::Text("m".into()), muted);
    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(volume_of(QUIETEST)))
    );
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.volume, volume_of(QUIETEST));
    assert_eq!(saved_volume(&store), None);
}

#[test]
fn muting_is_not_saved_and_the_next_session_restores_the_previous_volume() {
    let (mut runtime, executor, _, store) = started_with(Settings::default());
    let muted = Mods {
        shift: true,
        ..Mods::CMD
    };
    press(&mut runtime, Key::Down, Mods::CMD);
    assert_eq!(saved_volume(&store), None);
    press(&mut runtime, Key::Down, Mods::CMD);
    executor.advance(VOLUME_SAVE_DELAY);
    settle(&mut runtime, &executor);
    assert_eq!(saved_volume(&store), Some(QUIETEST));

    press(&mut runtime, Key::Text("m".into()), muted);
    executor.advance(VOLUME_SAVE_DELAY);
    settle(&mut runtime, &executor);
    assert_eq!(saved_volume(&store), Some(QUIETEST));
    let Some(current) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(current.volume, Volume::MUTED);

    let Some(saved) = store.saved() else {
        unreachable!("the previous volume was saved");
    };
    let connector = Arc::new(FakeConnector::default());
    let (restarted, _) = runtime_with(&connector, &store, saved, None);
    assert_eq!(
        connector.player.commands().first(),
        Some(&Command::SetVolume(volume_of(QUIETEST)))
    );
    let Some(restarted_player) = player(&restarted) else {
        unreachable!("the restarted browser has a player");
    };
    assert_eq!(restarted_player.volume, volume_of(QUIETEST));
}

#[test]
fn closing_right_after_a_volume_key_keeps_the_new_volume() {
    let (mut runtime, executor, _, store) = started_with(Settings::default());
    press(&mut runtime, Key::Down, Mods::CMD);
    assert_eq!(saved_volume(&store), None);

    runtime.update(|shell, _| {
        let _ = shell.close_requested();
    });
    settle(&mut runtime, &executor);

    assert_eq!(saved_volume(&store), Some(QUIETER));
}

#[test]
fn dragging_the_volume_slider_saves_for_the_next_session() {
    let (mut runtime, executor, connector, store) = started_with(Settings::default());
    runtime.frame(0.0);
    let Some(([x, y, width, height], _)) = runtime.presented(VOLUME_KEY) else {
        unreachable!("the volume slider is visible");
    };
    let point = (x + width * HALFWAY, y + height / 2.0);
    runtime.pointer_down(point.0, point.1);
    runtime.frame(0.0);
    runtime.pointer_up(point.0, point.1);
    runtime.frame(0.0);

    assert_eq!(
        last_command(&connector),
        Some(Command::SetVolume(volume_of(HALF_VOLUME)))
    );
    settle(&mut runtime, &executor);
    assert_eq!(saved_volume(&store), Some(HALF_VOLUME));

    let Some(saved) = store.saved() else {
        unreachable!("the dragged volume was saved");
    };
    let restarted_connector = Arc::new(FakeConnector::default());
    let (restarted, _) = runtime_with(&restarted_connector, &store, saved, None);
    assert_eq!(
        restarted_connector.player.commands().first(),
        Some(&Command::SetVolume(volume_of(HALF_VOLUME)))
    );
    let Some(restarted_player) = player(&restarted) else {
        unreachable!("the restarted browser has a player");
    };
    assert_eq!(restarted_player.volume, volume_of(HALF_VOLUME));
}

#[test]
fn remembered_modes_are_saved_and_restored_on_the_next_session() {
    let settings = Settings {
        mode_memory: ModeMemory::Remember,
        ..Settings::default()
    };
    let (mut runtime, executor, _, store) = started_with(settings);
    click(&mut runtime, SHUFFLE_KEY);
    click(&mut runtime, REPEAT_KEY);
    settle(&mut runtime, &executor);
    let Some(saved) = store.saved() else {
        unreachable!("the remembered modes were saved");
    };
    assert_eq!(saved.shuffle, ShuffleMode::On);
    assert_eq!(saved.repeat, RepeatMode::All);

    let connector = Arc::new(FakeConnector::default());
    let (restarted, _) = runtime_with(&connector, &store, saved, None);
    let Some(restarted_player) = player(&restarted) else {
        unreachable!("the restarted browser has a player");
    };
    assert_eq!(restarted_player.shuffle, ShuffleMode::On);
    assert_eq!(restarted_player.repeat, RepeatMode::All);
}

#[test]
fn forgotten_modes_are_not_saved() {
    let settings = Settings {
        shuffle: ShuffleMode::On,
        repeat: RepeatMode::All,
        ..Settings::default()
    };
    let (mut runtime, executor, _, store) = started_with(settings);
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.shuffle, ShuffleMode::Off);
    assert_eq!(player.repeat, RepeatMode::Off);
    click(&mut runtime, SHUFFLE_KEY);
    click(&mut runtime, REPEAT_KEY);
    settle(&mut runtime, &executor);
    assert_eq!(store.saved(), None);
}

#[test]
fn playback_preferences_are_sent_to_the_engine_on_start() {
    let stream_quality = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Opus,
    };
    let normalization = Normalization {
        mode: NormalizationMode::Track,
        ..Normalization::default()
    };
    let settings = Settings {
        mode_memory: ModeMemory::Remember,
        volume: volume_of(40),
        shuffle: ShuffleMode::On,
        repeat: RepeatMode::All,
        stream_quality,
        normalization,
        ..Settings::default()
    };
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (runtime, _) = runtime_with(&connector, &store, settings, None);
    let commands = connector.player.commands();
    assert!(commands.contains(&Command::SetVolume(volume_of(40))));
    assert!(commands.contains(&Command::SetStreamQuality(stream_quality)));
    assert!(commands.contains(&Command::SetNormalization(normalization)));
    let Some(player) = player(&runtime) else {
        unreachable!("the browser has a player");
    };
    assert_eq!(player.shuffle, ShuffleMode::On);
    assert_eq!(player.repeat, RepeatMode::All);
}

#[test]
fn a_volume_drag_taps_once_on_reaching_each_end() {
    let (mut runtime, _, _, _) = started_with(Settings::default());
    let Some(([x, y, width, height], _)) = runtime.presented(VOLUME_KEY) else {
        unreachable!("the volume slider is visible");
    };
    let y = y + height / 2.0;
    let tap = Haptic::Impact(ImpactStrength::Light);
    runtime.pointer_down(x + width * HALFWAY, y);
    runtime.frame(HAPTIC_GAP);
    runtime.take_haptics();
    for (target, expected) in [
        (PAST_END, vec![tap]),
        (FURTHER_PAST_END, vec![]),
        (HALFWAY, vec![]),
        (PAST_START, vec![tap]),
        (FURTHER_PAST_START, vec![]),
    ] {
        runtime.pointer_move(x + width * target, y);
        runtime.frame(HAPTIC_GAP);
        assert_eq!(runtime.take_haptics(), expected, "at {target}");
    }
    runtime.pointer_up(x + width * FURTHER_PAST_START, y);
    runtime.frame(HAPTIC_GAP);
    assert_eq!(runtime.take_haptics(), []);
}

#[test]
fn volume_keys_reaching_an_end_do_not_tap_the_trackpad() {
    let (mut runtime, _, _, _) = started_with(Settings::default());
    runtime.take_haptics();
    press(&mut runtime, Key::Down, Mods::CMD);
    press(&mut runtime, Key::Up, Mods::CMD);
    assert_eq!(runtime.take_haptics(), []);
}
