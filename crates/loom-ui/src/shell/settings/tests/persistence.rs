use std::sync::{Arc, Mutex};

use loom_audio::Command;
use loom_cache::Database;
use loom_domain::{
    AccentColor, AlbumLayout, AlbumSort, Bitrate, ContrastPreference, Crossfade, Decibels,
    HexColor, HistoryRecording, ModeMemory, MotionPreference, Normalization, NormalizationMode,
    PanelShare, RepeatMode, Settings, ShuffleMode, SidebarMode, SpatialAudio, StartView,
    StreamFormat, StreamQuality, Theme, UpdateChannel, Volume, WindowMaterial,
};

use super::super::SettingsSection;
use super::{Opened, TestResult};
use crate::SettingsStore;
use crate::fixtures::FakeLibrary;

const VOLUME_SETTING_ID: &str = "volume-setting";
const PREAMP_ID: &str = "normalization-preamp";
const CAP_128_ID: &str = "quality-128";
const MP3_FORMAT_ID: &str = "format-mp3";
const TRACK_NORMALIZATION_ID: &str = "normalization-track";
const REMEMBER_MODES_ID: &str = "remember-modes";
const DARK_THEME_ID: &str = "theme-dark";
const BLURRED_MATERIAL_ID: &str = "material-blurred";
const ALWAYS_ANIMATE_ID: &str = "motion-always";
const ACCENT_PINK_ID: &str = "accent-pink";

fn custom_hex(text: &str) -> HexColor {
    text.parse()
        .unwrap_or_else(|_| unreachable!("the hex color is valid"))
}

fn full_settings() -> Settings {
    Settings {
        theme: Theme::Dark,
        volume: Volume::try_from(37).unwrap_or_else(|_| unreachable!("the volume is valid")),
        mode_memory: ModeMemory::Remember,
        shuffle: ShuffleMode::On,
        repeat: RepeatMode::All,
        start_view: StartView::Artists,
        window_material: WindowMaterial::Blurred,
        accent: AccentColor::Custom(custom_hex("#7a52cc")),
        motion: MotionPreference::Reduced,
        album_sort: AlbumSort::Artist,
        album_layout: AlbumLayout::Grid,
        stream_quality: StreamQuality::Capped {
            bitrate: Bitrate::KBPS_96,
            format: StreamFormat::Mp3,
        },
        normalization: Normalization {
            mode: NormalizationMode::Album,
            preamp: Decibels::try_from(-4.5).unwrap_or_else(|_| unreachable!("preamp finite")),
        },
        update_channel: UpdateChannel::Nightly,
        spatial_audio: SpatialAudio::Always,
        history_recording: HistoryRecording::Off,
        sidebar: SidebarMode::Compact,
        contrast: ContrastPreference::Standard,
        now_playing_panel: PanelShare::try_from(0.4).ok(),
        crossfade: Crossfade::try_from(6).unwrap_or_else(|_| unreachable!("crossfade in range")),
    }
}

#[test]
fn settings_written_by_gpui_store_are_read_identically_by_rune() -> TestResult {
    let database = Database::open_in_memory()?;
    let store = Arc::new(Mutex::new(database));
    let written = full_settings();
    <Mutex<Database> as SettingsStore>::save(store.as_ref(), &written)?;
    let loaded = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .settings()?;
    assert_eq!(loaded, written);

    let store_trait: Arc<dyn SettingsStore> = store.clone();
    let connector = Arc::new(crate::fixtures::FakeConnector::with_library(
        FakeLibrary::default(),
    ));
    let executor = Arc::new(crate::background::manual::ManualExecutor::new());
    let server = crate::shell::test_support::require_fixture(crate::fixtures::saved_server().ok());
    let app = crate::shell::app_with_executor(
        crate::shell::Startup {
            saved_server: Some(server),
            settings: loaded,
            output_device: None,
            updater: None,
            media: None,
        },
        connector.clone() as Arc<dyn crate::ServerConnector>,
        store_trait,
        executor.clone() as Arc<dyn crate::Executor>,
    );
    let mut runtime = app.headless_runtime(crate::shell::INITIAL_SIZE, rune::Env::default());
    crate::shell::test_support::pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);
    assert_eq!(runtime.state.settings, written);
    assert_eq!(
        runtime.state.screen_page(),
        Some(crate::shell::Page::Library(
            crate::shell::LibraryView::Artists
        ))
    );
    assert_eq!(
        runtime
            .state
            .active_theme(false, crate::ContrastLevel::Standard)
            .appearance,
        crate::Appearance::Dark
    );
    assert_eq!(
        runtime
            .state
            .active_theme(false, crate::ContrastLevel::Standard)
            .palette
            .accent,
        crate::accent_color(written.accent).unwrap_or_else(|| unreachable!("custom color"))
    );
    let commands = connector.player.commands();
    assert!(commands.contains(&Command::SetVolume(written.volume)));
    assert!(commands.contains(&Command::SetStreamQuality(written.stream_quality)));
    assert!(commands.contains(&Command::SetNormalization(written.normalization)));
    assert!(commands.contains(&Command::SetCrossfade(written.crossfade)));
    Ok(())
}

#[test]
fn settings_written_by_rune_ui_are_read_identically_by_gpui_loader() -> TestResult {
    let database = Database::open_in_memory()?;
    let store = Arc::new(Mutex::new(database));
    let store_trait: Arc<dyn SettingsStore> = store.clone();
    let connector = Arc::new(crate::fixtures::FakeConnector::with_library(
        FakeLibrary::default(),
    ));
    let executor = Arc::new(crate::background::manual::ManualExecutor::new());
    let server = crate::shell::test_support::require_fixture(crate::fixtures::saved_server().ok());
    let app = crate::shell::app_with_executor(
        crate::shell::Startup {
            saved_server: Some(server),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        connector.clone() as Arc<dyn crate::ServerConnector>,
        store_trait,
        executor.clone() as Arc<dyn crate::Executor>,
    );
    let mut runtime = app.headless_runtime(crate::shell::INITIAL_SIZE, rune::Env::default());
    runtime.set_key_platform(rune::KeyPlatform::Mac);
    crate::shell::test_support::pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);

    let click = |runtime: &mut rune::Runtime<super::super::Shell>, key: &str| {
        crate::shell::test_support::click(runtime, key);
    };

    runtime.update(|shell, tx| shell.open_settings(SettingsSection::Appearance, tx));
    runtime.frame(0.0);
    click(&mut runtime, DARK_THEME_ID);
    click(&mut runtime, BLURRED_MATERIAL_ID);
    click(&mut runtime, ALWAYS_ANIMATE_ID);
    click(&mut runtime, ACCENT_PINK_ID);

    runtime.update(|shell, tx| shell.open_settings(SettingsSection::Playback, tx));
    runtime.frame(0.0);
    click(&mut runtime, CAP_128_ID);
    click(&mut runtime, MP3_FORMAT_ID);
    click(&mut runtime, TRACK_NORMALIZATION_ID);
    click(&mut runtime, REMEMBER_MODES_ID);
    super::drag(&mut runtime, VOLUME_SETTING_ID, 0.2, 0.6);
    super::drag(&mut runtime, PREAMP_ID, 0.5, 0.75);

    crate::shell::test_support::pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);

    let loaded_by_gpui = store
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .settings()?;
    assert_eq!(loaded_by_gpui, runtime.state.settings);
    assert_eq!(loaded_by_gpui.theme, Theme::Dark);
    assert_eq!(loaded_by_gpui.window_material, WindowMaterial::Blurred);
    assert_eq!(loaded_by_gpui.motion, MotionPreference::Always);
    assert_eq!(
        loaded_by_gpui.accent,
        AccentColor::Swatch(loom_domain::Hue::Pink)
    );
    assert_eq!(loaded_by_gpui.mode_memory, ModeMemory::Remember);
    assert_eq!(
        loaded_by_gpui.stream_quality,
        StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Mp3,
        }
    );
    assert_eq!(loaded_by_gpui.normalization.mode, NormalizationMode::Track);
    assert_eq!(loaded_by_gpui.normalization.preamp.value(), 6.0);
    assert_eq!(loaded_by_gpui.volume.percent(), 60);

    let reopened = Opened::memory(FakeLibrary::default(), loaded_by_gpui);
    assert_eq!(reopened.runtime.state.settings, loaded_by_gpui);
    Ok(())
}

#[test]
fn live_changes_apply_without_restart_or_save_delay() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Playback);
    let commands_before = opened.commands().len();
    opened.click(TRACK_NORMALIZATION_ID);
    assert!(opened.commands().len() > commands_before);
    assert_eq!(
        opened.commands().last().and_then(|c| match c {
            Command::SetNormalization(n) => Some(n.mode),
            _ => None,
        }),
        Some(NormalizationMode::Track)
    );
    assert_eq!(opened.store.saved().map(|s| s.normalization.mode), None);
    opened.pump();
    assert_eq!(
        opened.store.saved().map(|s| s.normalization.mode),
        Some(NormalizationMode::Track)
    );

    opened.open_section(SettingsSection::Appearance);
    opened.click(DARK_THEME_ID);
    assert_eq!(
        opened
            .runtime
            .state
            .active_theme(false, crate::ContrastLevel::Standard)
            .appearance,
        crate::Appearance::Dark
    );
}
