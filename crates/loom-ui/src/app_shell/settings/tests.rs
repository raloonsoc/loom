use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::component::Theme as KitTheme;
use gpui_kit::test::{TestEventExt, TestWindowExt};
use gpui_kit::{AnyWindowHandle, Hsla, MouseButton, TestAppContext, WindowAppearance, point};
use loom_audio::Command;
use loom_domain::{
    AccentColor, Bitrate, Hue, MotionPreference, NormalizationMode, PlaybackEvent, RepeatMode,
    ShuffleMode, StartView, StreamFormat, Theme, TrackId, Volume, WindowMaterial,
};

use super::accent::{ACCENT_THEME_ID, CUSTOM_ACCENT_INPUT_ID, swatch_id};
use super::appearance::{
    ALWAYS_ANIMATE_ID, BLURRED_MATERIAL_ID, DARK_THEME_ID, OPAQUE_MATERIAL_ID, REDUCED_MOTION_ID,
};
use super::general::START_ON_ARTISTS_ID;
use super::playback::{
    CAP_128_ID, MP3_FORMAT_ID, NORMALIZATION_OFF_ID, ORIGINAL_QUALITY_ID, PREAMP_ID,
    REMEMBER_MODES_ID, TRACK_NORMALIZATION_ID, VOLUME_SETTING_ID,
};
use super::servers::SIGN_OUT_ID;
use super::*;
use crate::app_shell::album_detail::track_id;
use crate::app_shell::album_grid::card_id;
use crate::app_shell::player_bar::{EVENT_POLL_INTERVAL, REPEAT_ID, SHUFFLE_ID, VOLUME_ID};
use crate::app_shell::sidebar::{LibraryView, SETTINGS_ENTRY_ID};
use crate::app_shell::test_support::{
    FakeConnector, MemorySettings, click, open_shell_with, saved_server,
};
use crate::app_shell::title_bar::Breadcrumb;
use crate::keymap::OPEN_SETTINGS_KEYS;
use crate::theme::{Appearance, active_appearance, contrast, hue_color, palette};

mod appearance;
mod playback;

struct Opened {
    window: AnyWindowHandle,
    shell: Entity<AppShell>,
    connector: Arc<FakeConnector>,
}

fn open(cx: &mut TestAppContext, settings: &Arc<MemorySettings>) -> Option<Opened> {
    let connector = Arc::new(FakeConnector::default());
    let server = saved_server().ok()?;
    let (window, shell) =
        open_shell_with(cx, Arc::clone(&connector), settings, Some(server)).ok()?;
    cx.run_until_parked();
    Some(Opened {
        window,
        shell,
        connector,
    })
}

fn page(opened: &Opened, cx: &TestAppContext) -> Option<Page> {
    cx.read(|cx| match &opened.shell.read(cx).screen {
        Screen::Library { page, .. } => Some(*page),
        Screen::Connect(_) => None,
    })
}

fn open_section(cx: &mut TestAppContext, opened: &Opened, section: SettingsSection) {
    let pressed = cx.update_window(opened.window, |_, window, cx| {
        window.press(OPEN_SETTINGS_KEYS, cx);
    });
    assert!(pressed.is_ok(), "the settings shortcut is pressed");
    assert!(click(cx, opened.window, section.entry_id()).is_some());
}

fn saved(settings: &MemorySettings) -> Settings {
    settings.saved().unwrap_or_default()
}

#[gpui::test]
fn the_shortcut_and_the_sidebar_open_settings_and_the_breadcrumb_names_the_section(
    cx: &mut TestAppContext,
) {
    let opened = open(cx, &Arc::default());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    open_section(cx, &opened, SettingsSection::Playback);
    assert_eq!(
        page(&opened, cx),
        Some(Page::Settings(SettingsSection::Playback))
    );
    assert_eq!(
        cx.update(|cx| opened.shell.update(cx, |shell, cx| shell.breadcrumb(cx))),
        Some(Breadcrumb {
            root: "Settings",
            leaf: Some(SettingsSection::Playback.label().into()),
            caption: None,
        })
    );

    assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());
    assert_eq!(page(&opened, cx), Some(Page::Library(LibraryView::Albums)));

    assert!(click(cx, opened.window, SETTINGS_ENTRY_ID).is_some());
    assert_eq!(
        page(&opened, cx),
        Some(Page::Settings(SettingsSection::General))
    );
}

#[gpui::test]
fn the_library_opens_on_the_chosen_start_view(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    open_section(cx, &opened, SettingsSection::General);
    assert!(click(cx, opened.window, START_ON_ARTISTS_ID).is_some());
    assert_eq!(saved(&settings).start_view, StartView::Artists);

    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    let Some(restarted) = restarted else { return };
    assert_eq!(
        page(&restarted, cx),
        Some(Page::Library(LibraryView::Artists))
    );
}

#[gpui::test]
fn signing_out_forgets_the_server_and_returns_to_connect(cx: &mut TestAppContext) {
    let opened = open(cx, &Arc::default());
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    open_section(cx, &opened, SettingsSection::Servers);
    assert!(click(cx, opened.window, SIGN_OUT_ID).is_some());

    assert_eq!(
        opened.connector.forgotten(),
        saved_server().into_iter().collect::<Vec<_>>()
    );
    assert!(cx.read(|cx| matches!(opened.shell.read(cx).screen, Screen::Connect(_))));
}
