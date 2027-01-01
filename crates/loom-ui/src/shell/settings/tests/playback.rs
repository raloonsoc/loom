use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    Bitrate, Crossfade, Decibels, ModeMemory, Normalization, NormalizationMode, RepeatMode,
    Settings, ShuffleMode, SpatialAudio, StreamFormat, StreamQuality, Volume,
};
use rune::{Haptic, ImpactStrength};

use super::super::SettingsSection;
use super::{Opened, REPEAT_KEY, SHUFFLE_KEY, click, drag, drag_points, play_first, text_present};
use crate::fixtures::FakeLibrary;

pub(super) const VOLUME_SETTING_ID: &str = "volume-setting";
pub(super) const CROSSFADE_ID: &str = "crossfade";
pub(super) const PREAMP_ID: &str = "normalization-preamp";
const REMEMBER_MODES_ID: &str = "remember-modes";
const CAP_128_ID: &str = "quality-128";
const ORIGINAL_QUALITY_ID: &str = "quality-original";
const MP3_FORMAT_ID: &str = "format-mp3";
const OPUS_FORMAT_ID: &str = "format-opus";
const TRACK_NORMALIZATION_ID: &str = "normalization-track";
const NORMALIZATION_OFF_ID: &str = "normalization-off";
const NORMALIZATION_ALBUM_ID: &str = "normalization-album";
const NORMALIZATION_AUTOMATIC_ID: &str = "normalization-automatic";
const PLAYER_VOLUME_KEY: &str = "player-volume";
const SPATIAL_AUDIO_OFF_ID: &str = "spatial-audio-off";
const SPATIAL_AUDIO_ALWAYS_ID: &str = "spatial-audio-always";
const HALFWAY: f32 = 0.5;
const PREAMP_SIX_DB_FRACTION: f32 = 0.75;
const START_FRACTION: f32 = 0.2;
const SIX_SECONDS: u8 = 6;
const HALF_VOLUME: u8 = 50;
const PAST_START: f32 = -0.2;
const HAPTIC_GAP: f64 = 0.05;

fn volume(percent: u8) -> Volume {
    Volume::try_from(percent).unwrap_or_else(|_| unreachable!("the volume is in range"))
}

fn crossfade(seconds: u8) -> Crossfade {
    Crossfade::try_from(seconds).unwrap_or_else(|_| unreachable!("the crossfade is in range"))
}

fn preamp(value: f32) -> Decibels {
    Decibels::try_from(value).unwrap_or_else(|_| unreachable!("the preamp is finite"))
}

fn last_command(commands: &[Command]) -> Option<&Command> {
    commands.last()
}

#[test]
fn volume_setting_changes_playback_live_and_is_saved_for_next_session() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    assert!(opened.runtime.presented(VOLUME_SETTING_ID).is_some());
    assert!(text_present(
        &opened.runtime,
        "Changes the player volume. Loom opens at the last volume used"
    ));
    let (start, target) = drag_points(&opened.runtime, VOLUME_SETTING_ID, START_FRACTION, HALFWAY);
    opened.runtime.pointer_down(start.0, start.1);
    opened.runtime.frame(0.0);
    opened.runtime.pointer_move(target.0, target.1);
    opened.runtime.frame(0.0);
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetVolume(volume(HALF_VOLUME))),
        "commands={:?} draft={:?} bounds={:?}",
        opened.commands(),
        opened.runtime.state.settings_ui.volume_draft,
        opened.runtime.presented(VOLUME_SETTING_ID)
    );
    assert_eq!(opened.runtime.state.settings.volume.percent(), 100);
    opened.runtime.pointer_up(target.0, target.1);
    opened.runtime.frame(0.0);
    opened.pump();
    assert_eq!(opened.saved().volume.percent(), HALF_VOLUME);
    assert!(text_present(&opened.runtime, "50%"));
    let reopened = opened.reopen(FakeLibrary::default());
    assert_eq!(
        reopened.commands().first(),
        Some(&Command::SetVolume(volume(HALF_VOLUME)))
    );
}

#[test]
fn player_bar_volume_is_still_saved_for_next_session() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    play_first(&mut opened);
    drag(
        &mut opened.runtime,
        PLAYER_VOLUME_KEY,
        START_FRACTION,
        HALFWAY,
    );
    opened.executor.advance(Duration::from_millis(600));
    opened.pump();
    assert_eq!(opened.saved().volume.percent(), HALF_VOLUME);
    let reopened = opened.reopen(FakeLibrary::default());
    assert_eq!(
        reopened.commands().first(),
        Some(&Command::SetVolume(volume(HALF_VOLUME)))
    );
}

#[test]
fn crossfade_starts_off_and_is_saved_sent_to_engine_and_restored() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    assert!(text_present(
        &opened.runtime,
        "Overlaps the end of a song with the next one"
    ));
    assert!(!text_present(&opened.runtime, "6 s"));
    let sent = opened.commands().len();

    let (start, target) = drag_points(&opened.runtime, CROSSFADE_ID, START_FRACTION, HALFWAY);
    opened.runtime.pointer_down(start.0, start.1);
    opened.runtime.frame(0.0);
    opened.runtime.pointer_move(target.0, target.1);
    opened.runtime.frame(0.0);
    assert!(text_present(&opened.runtime, "6 s"));
    assert_eq!(opened.commands().len(), sent);
    opened.runtime.pointer_up(target.0, target.1);
    opened.runtime.frame(0.0);
    opened.pump();

    let chosen = Command::SetCrossfade(crossfade(SIX_SECONDS));
    assert_eq!(opened.saved().crossfade, crossfade(SIX_SECONDS));
    assert_eq!(last_command(&opened.commands()), Some(&chosen));

    let mut reopened = opened.reopen(FakeLibrary::default());
    assert!(reopened.commands().contains(&chosen));
    reopened.open_section(SettingsSection::Playback);
    drag(&mut reopened.runtime, CROSSFADE_ID, HALFWAY, PAST_START);
    reopened.pump();
    assert_eq!(reopened.saved().crossfade, Crossfade::OFF);
    assert_eq!(
        last_command(&reopened.commands()),
        Some(&Command::SetCrossfade(Crossfade::OFF))
    );
}

#[test]
fn volume_normalization_is_saved_sent_to_engine_and_restored() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    assert!(opened.runtime.presented(NORMALIZATION_OFF_ID).is_some());
    assert!(opened.runtime.presented(NORMALIZATION_ALBUM_ID).is_some());
    assert!(
        opened
            .runtime
            .presented(NORMALIZATION_AUTOMATIC_ID)
            .is_some()
    );
    assert!(opened.runtime.presented(PREAMP_ID).is_none());
    click(&mut opened.runtime, TRACK_NORMALIZATION_ID);
    let after_track = Normalization {
        mode: NormalizationMode::Track,
        preamp: preamp(0.0),
    };
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetNormalization(after_track))
    );
    assert_eq!(
        opened.runtime.state.settings.normalization.mode,
        NormalizationMode::Track
    );
    assert!(opened.runtime.presented(PREAMP_ID).is_some());

    let (start, target) = drag_points(&opened.runtime, PREAMP_ID, 0.5, PREAMP_SIX_DB_FRACTION);
    opened.runtime.pointer_down(start.0, start.1);
    opened.runtime.frame(0.0);
    opened.runtime.pointer_move(target.0, target.1);
    opened.runtime.frame(0.0);
    assert_eq!(
        opened.runtime.state.settings.normalization.preamp.value(),
        0.0
    );
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetNormalization(after_track))
    );
    opened.runtime.pointer_up(target.0, target.1);
    opened.runtime.frame(0.0);
    opened.pump();

    let chosen = Normalization {
        mode: NormalizationMode::Track,
        preamp: preamp(6.0),
    };
    assert_eq!(opened.saved().normalization, chosen);
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetNormalization(chosen))
    );
    assert!(text_present(&opened.runtime, "6 dB"));

    let mut reopened = opened.reopen(FakeLibrary::default());
    assert!(
        reopened
            .commands()
            .contains(&Command::SetNormalization(chosen))
    );
    reopened.open_section(SettingsSection::Playback);
    click(&mut reopened.runtime, NORMALIZATION_OFF_ID);
    let off = Normalization {
        mode: NormalizationMode::Off,
        preamp: preamp(6.0),
    };
    assert_eq!(
        last_command(&reopened.commands()),
        Some(&Command::SetNormalization(off))
    );
    reopened.pump();
    assert_eq!(reopened.saved().normalization, off);
    assert!(reopened.runtime.presented(PREAMP_ID).is_none());
}

#[test]
fn stream_quality_is_saved_sent_to_engine_and_restored() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    assert!(opened.runtime.presented(OPUS_FORMAT_ID).is_none());
    click(&mut opened.runtime, CAP_128_ID);
    let capped_opus = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Opus,
    };
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetStreamQuality(capped_opus))
    );
    assert!(opened.runtime.presented(OPUS_FORMAT_ID).is_some());
    assert!(opened.runtime.presented(MP3_FORMAT_ID).is_some());
    click(&mut opened.runtime, MP3_FORMAT_ID);
    let mp3 = StreamQuality::Capped {
        bitrate: Bitrate::KBPS_128,
        format: StreamFormat::Mp3,
    };
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetStreamQuality(mp3))
    );
    opened.pump();
    assert_eq!(opened.saved().stream_quality, mp3);

    let mut restarted = opened.reopen(FakeLibrary::default());
    assert!(
        restarted
            .commands()
            .contains(&Command::SetStreamQuality(mp3))
    );
    restarted.open_section(SettingsSection::Playback);
    click(&mut restarted.runtime, ORIGINAL_QUALITY_ID);
    restarted.pump();
    assert_eq!(restarted.saved().stream_quality, StreamQuality::Original);
    assert_eq!(
        last_command(&restarted.commands()),
        Some(&Command::SetStreamQuality(StreamQuality::Original))
    );
    assert!(restarted.runtime.presented(OPUS_FORMAT_ID).is_none());
    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetStreamQuality(mp3))
    );
}

#[test]
fn bitrate_choices_cover_all_caps() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    for key in [
        "quality-original",
        "quality-192",
        "quality-128",
        "quality-96",
        "quality-64",
    ] {
        assert!(opened.runtime.presented(key).is_some(), "missing {key}");
    }
}

#[test]
fn enabling_remember_modes_snapshots_current_player_modes() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    play_first(&mut opened);
    click(&mut opened.runtime, SHUFFLE_KEY);
    click(&mut opened.runtime, REPEAT_KEY);
    assert_eq!(opened.runtime.state.settings.shuffle, ShuffleMode::Off);
    opened.open_section(SettingsSection::Playback);
    click(&mut opened.runtime, REMEMBER_MODES_ID);
    opened.pump();
    let saved = opened.saved();
    assert_eq!(saved.mode_memory, ModeMemory::Remember);
    assert_eq!(saved.shuffle, ShuffleMode::On);
    assert_eq!(saved.repeat, RepeatMode::All);
}

#[test]
fn remembered_shuffle_and_repeat_are_restored_on_next_session() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    play_first(&mut opened);
    opened.open_section(SettingsSection::Playback);
    assert_ne!(
        opened.runtime.state.settings.mode_memory,
        ModeMemory::Remember
    );
    click(&mut opened.runtime, REMEMBER_MODES_ID);
    click(&mut opened.runtime, SHUFFLE_KEY);
    click(&mut opened.runtime, REPEAT_KEY);
    opened.pump();
    let saved = opened.saved();
    assert_eq!(saved.mode_memory, ModeMemory::Remember);
    assert_eq!(saved.shuffle, ShuffleMode::On);
    assert_eq!(saved.repeat, RepeatMode::All);
    let reopened = opened.reopen(FakeLibrary::default());
    assert_eq!(
        reopened
            .runtime
            .state
            .player()
            .map(crate::shell::player_bar::Player::modes),
        Some((ShuffleMode::On, RepeatMode::All))
    );

    let mut forgetting = Opened::memory(
        FakeLibrary::default(),
        Settings {
            mode_memory: ModeMemory::Remember,
            ..Settings::default()
        },
    );
    play_first(&mut forgetting);
    forgetting.open_section(SettingsSection::Playback);
    click(&mut forgetting.runtime, REMEMBER_MODES_ID);
    forgetting.pump();
    assert_eq!(forgetting.saved().mode_memory, ModeMemory::Forget);
    let shuffle_before = forgetting.saved().shuffle;
    click(&mut forgetting.runtime, SHUFFLE_KEY);
    forgetting.pump();
    assert_eq!(forgetting.saved().shuffle, shuffle_before);
}

#[test]
fn a_volume_setting_drag_taps_once_on_reaching_an_end() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    let (start, muted) = drag_points(&opened.runtime, VOLUME_SETTING_ID, HALFWAY, PAST_START);
    opened.runtime.pointer_down(start.0, start.1);
    opened.runtime.frame(HAPTIC_GAP);
    opened.runtime.take_haptics();
    opened.runtime.pointer_move(muted.0, muted.1);
    opened.runtime.frame(HAPTIC_GAP);
    assert_eq!(
        opened.runtime.take_haptics(),
        [Haptic::Impact(ImpactStrength::Light)]
    );
    opened.runtime.pointer_move(muted.0 - 1.0, muted.1);
    opened.runtime.frame(HAPTIC_GAP);
    opened.runtime.pointer_up(muted.0 - 1.0, muted.1);
    opened.runtime.frame(HAPTIC_GAP);
    assert_eq!(opened.runtime.take_haptics(), []);
}

#[test]
fn the_dolby_atmos_setting_is_offered_only_where_the_system_player_exists() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);

    assert!(opened.runtime.presented(SPATIAL_AUDIO_OFF_ID).is_none());
}

#[test]
fn choosing_a_dolby_atmos_mode_reaches_the_engine_and_is_saved() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.connector.player.offer_spatial_audio();
    opened.open_section(SettingsSection::Playback);
    assert!(text_present(&opened.runtime, "Dolby Atmos"));

    opened.click(SPATIAL_AUDIO_OFF_ID);
    opened.pump();

    assert_eq!(
        last_command(&opened.commands()),
        Some(&Command::SetSpatialAudio(SpatialAudio::Off))
    );
    assert_eq!(opened.saved().spatial_audio, SpatialAudio::Off);
    let reopened = opened.reopen(FakeLibrary::default());
    assert!(
        reopened
            .commands()
            .contains(&Command::SetSpatialAudio(SpatialAudio::Off))
    );
    opened.click(SPATIAL_AUDIO_ALWAYS_ID);
    opened.pump();
    assert_eq!(opened.saved().spatial_audio, SpatialAudio::Always);
}
