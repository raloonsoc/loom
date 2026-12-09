mod accent;
mod appearance;
pub(super) mod controls;
mod general;
mod library;
mod page;
mod playback;
mod scan_card;
mod servers;
mod shared_links;

#[cfg(test)]
pub(super) use scan_card::START_SCAN_ID;
#[cfg(test)]
pub(super) use shared_links::shared_link_id;
mod shortcuts;

use std::sync::Arc;

use gpui_kit::base::{ReduceMotionPreference, set_reduce_motion_preference};
use gpui_kit::component::input::InputState;
use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{
    App, AppContext, Context, Entity, Point, ScrollHandle, Subscription, Task, Window,
    WindowAppearance,
};
use loom_domain::{
    Decibels, ModeMemory, MotionPreference, Normalization, Settings, StreamQuality, Volume,
};

use self::accent::custom_accent_field;
use super::connect_server::ConnectForm;
use super::library::LibraryContent;
use super::player_bar::{ModesChanged, PlayerBar, volume_at};
use super::{AppShell, Page, Screen};
use crate::assets::IconName;
use crate::theme::{Appearance, apply_theme};
use crate::window_material::{apply_material, usable_material};

const MAX_VOLUME_PERCENT: f32 = 100.0;
const MAX_PREAMP_DECIBELS: f32 = 12.0;
const PREAMP_STEP_DECIBELS: f32 = 1.0;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum SettingsSection {
    #[default]
    General,
    Library,
    Servers,
    Playback,
    Shortcuts,
    Appearance,
}

impl SettingsSection {
    pub(super) const ALL: [Self; 6] = [
        Self::General,
        Self::Library,
        Self::Servers,
        Self::Playback,
        Self::Shortcuts,
        Self::Appearance,
    ];

    pub(super) const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Library => "Library",
            Self::Servers => "Servers",
            Self::Playback => "Playback",
            Self::Shortcuts => "Shortcuts",
            Self::Appearance => "Appearance",
        }
    }

    pub(super) const fn subtitle(self) -> &'static str {
        match self {
            Self::General => "How Loom starts.",
            Self::Library => "What Loom shows from your server.",
            Self::Servers => "Subsonic and OpenSubsonic servers Loom streams from.",
            Self::Playback => "How Loom plays your music.",
            Self::Shortcuts => "Keyboard shortcuts available anywhere in Loom.",
            Self::Appearance => "Choose how Loom looks.",
        }
    }

    pub(super) const fn icon(self) -> IconName {
        match self {
            Self::General => IconName::Settings,
            Self::Library => IconName::Folder,
            Self::Servers => IconName::Server,
            Self::Playback => IconName::MusicNote,
            Self::Shortcuts => IconName::Keyboard,
            Self::Appearance => IconName::PaintBoard,
        }
    }

    pub(super) const fn entry_id(self) -> &'static str {
        match self {
            Self::General => "settings-general",
            Self::Library => "settings-library",
            Self::Servers => "settings-servers",
            Self::Playback => "settings-playback",
            Self::Shortcuts => "settings-shortcuts",
            Self::Appearance => "settings-appearance",
        }
    }
}

pub(super) struct SettingsControls {
    pub(super) scroll: ScrollHandle,
    startup_volume: Entity<SliderState>,
    preamp: Entity<SliderState>,
    custom_accent: Entity<InputState>,
    saving: Option<Task<()>>,
    _startup_volume_changed: Subscription,
    _preamp_changed: Subscription,
    _custom_accent_typed: Subscription,
}

impl SettingsControls {
    pub(super) fn new(settings: Settings, window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let startup_volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(MAX_VOLUME_PERCENT)
                .step(1.0)
                .default_value(f32::from(settings.volume.percent()))
        });
        let startup_volume_changed =
            cx.subscribe(&startup_volume, |shell, _, event: &SliderEvent, cx| {
                let SliderEvent::Release(value) = event else {
                    return;
                };
                if let Some(volume) = volume_at(value.end()) {
                    shell.change_settings(|settings| settings.volume = volume, cx);
                }
            });
        let preamp = cx.new(|_| {
            SliderState::new()
                .min(-MAX_PREAMP_DECIBELS)
                .max(MAX_PREAMP_DECIBELS)
                .step(PREAMP_STEP_DECIBELS)
                .default_value(settings.normalization.preamp.value())
        });
        let preamp_changed = cx.subscribe(&preamp, |shell, _, event: &SliderEvent, cx| {
            let SliderEvent::Release(value) = event else {
                return;
            };
            let Ok(preamp) = Decibels::try_from(value.end()) else {
                return;
            };
            let normalization = Normalization {
                preamp,
                ..shell.settings.normalization
            };
            shell.set_normalization(normalization, cx);
        });
        let (custom_accent, custom_accent_typed) = custom_accent_field(settings, window, cx);
        Self {
            scroll: ScrollHandle::new(),
            startup_volume,
            preamp,
            custom_accent,
            saving: None,
            _startup_volume_changed: startup_volume_changed,
            _preamp_changed: preamp_changed,
            _custom_accent_typed: custom_accent_typed,
        }
    }
}

pub(super) fn apply_look(
    settings: Settings,
    system: WindowAppearance,
    window: &mut Window,
    cx: &mut App,
) {
    let appearance = apply_palette(settings, system, cx);
    apply_material(window, settings.window_material, appearance.is_dark());
    apply_motion(settings.motion, cx);
}

fn apply_motion(motion: MotionPreference, cx: &mut App) {
    let preference = match motion {
        MotionPreference::System => ReduceMotionPreference::System,
        MotionPreference::Always => ReduceMotionPreference::Allow,
        MotionPreference::Reduced => ReduceMotionPreference::Reduce,
    };
    set_reduce_motion_preference(preference, cx);
}

fn apply_palette(settings: Settings, system: WindowAppearance, cx: &mut App) -> Appearance {
    apply_theme(
        settings.theme,
        usable_material(settings.window_material),
        settings.accent,
        system,
        cx,
    )
}

impl AppShell {
    pub(super) fn open_settings(&mut self, section: SettingsSection, cx: &mut Context<Self>) {
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        if *page != Page::Settings(section) {
            self.controls.scroll.set_offset(Point::default());
        }
        *page = Page::Settings(section);
        self.collapse_now_playing(cx);
        cx.notify();
    }

    pub(super) fn change_settings(
        &mut self,
        change: impl FnOnce(&mut Settings),
        cx: &mut Context<Self>,
    ) {
        let mut changed = self.settings;
        change(&mut changed);
        if changed == self.settings {
            return;
        }
        self.settings = changed;
        apply_palette(changed, self.system_appearance, cx);
        self.save_settings(cx);
        cx.notify();
    }

    fn save_settings(&mut self, cx: &Context<Self>) {
        let store = Arc::clone(&self.settings_store);
        let settings = self.settings;
        let previous = self.controls.saving.take();
        self.controls.saving = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            if let Err(error) = store.save(&settings) {
                tracing::warn!(%error, "could not save the settings");
            }
        }));
    }

    pub(super) fn change_look(
        &mut self,
        change: impl FnOnce(&mut Settings),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_settings(change, cx);
        apply_look(self.settings, self.system_appearance, window, cx);
    }

    pub(super) fn remember_volume(
        &mut self,
        volume: Volume,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.change_settings(|settings| settings.volume = volume, cx);
        self.controls.startup_volume.update(cx, |slider, cx| {
            slider.set_value(f32::from(volume.percent()), window, cx);
        });
    }

    pub(super) fn remember_modes(&mut self, modes: ModesChanged, cx: &mut Context<Self>) {
        if self.settings.mode_memory != ModeMemory::Remember {
            return;
        }
        self.change_settings(
            |settings| {
                settings.shuffle = modes.shuffle;
                settings.repeat = modes.repeat;
            },
            cx,
        );
    }

    fn set_mode_memory(&mut self, memory: ModeMemory, cx: &mut Context<Self>) {
        let modes = self.player_bar().map(|bar| bar.read(cx).modes());
        self.change_settings(
            |settings| {
                settings.mode_memory = memory;
                if let Some(modes) = modes {
                    settings.shuffle = modes.shuffle;
                    settings.repeat = modes.repeat;
                }
            },
            cx,
        );
    }

    fn set_stream_quality(&mut self, quality: StreamQuality, cx: &mut Context<Self>) {
        self.change_settings(|settings| settings.stream_quality = quality, cx);
        if let Some(bar) = self.player_bar() {
            bar.update(cx, |bar, _| bar.set_stream_quality(quality));
        }
    }

    fn set_normalization(&mut self, normalization: Normalization, cx: &mut Context<Self>) {
        self.change_settings(|settings| settings.normalization = normalization, cx);
        if let Some(bar) = self.player_bar() {
            bar.read(cx).set_normalization(normalization);
        }
    }

    pub(super) fn player_bar(&self) -> Option<&Entity<PlayerBar>> {
        match &self.screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.player_bar.as_ref(),
            Screen::Library { .. } | Screen::Connect(_) => None,
        }
    }

    fn sign_out(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Screen::Library { server, .. } = &self.screen else {
            return;
        };
        let server = server.clone();
        let connector = Arc::clone(&self.connector);
        cx.spawn_in(window, async move |shell, cx| {
            let forgotten = cx
                .background_spawn(async move { connector.forget(&server) })
                .await;
            if let Err(error) = forgotten {
                tracing::warn!(%error, "could not forget the server");
                return;
            }
            if shell
                .update_in(cx, |shell, window, cx| {
                    shell.screen = Screen::Connect(ConnectForm::new(window, cx));
                    cx.notify();
                })
                .is_err()
            {
                tracing::debug!("the app shell closed before signing out finished");
            }
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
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
        ALWAYS_ANIMATE_ID, BLURRED_MATERIAL_ID, DARK_THEME_ID, OPAQUE_MATERIAL_ID,
        REDUCED_MOTION_ID,
    };
    use super::general::START_ON_ARTISTS_ID;
    use super::playback::{
        CAP_128_ID, MP3_FORMAT_ID, NORMALIZATION_OFF_ID, ORIGINAL_QUALITY_ID, PREAMP_ID,
        REMEMBER_MODES_ID, STARTUP_VOLUME_ID, TRACK_NORMALIZATION_ID,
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

    const SLIDER_TRACK_ID: &str = "slider-bar-container";
    const FIRST_TRACK: &str = "album-0-track-0";
    const HALFWAY: f32 = 0.5;
    const HALF_VOLUME: u8 = 50;
    const THREE_QUARTERS: f32 = 0.75;
    const PREAMP_AT_THREE_QUARTERS: f32 = 6.0;
    const READABLE_CONTRAST: f32 = 4.5;
    const PARTIAL_HEX: &str = "#ff00";
    const HEX_REST: &str = "aa";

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
    fn choosing_dark_repaints_the_shell_and_survives_a_restart(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        cx.update(|cx| {
            apply_theme(
                Theme::Light,
                WindowMaterial::Opaque,
                AccentColor::Theme,
                WindowAppearance::Light,
                cx,
            )
        });

        open_section(cx, &opened, SettingsSection::Appearance);
        assert!(click(cx, opened.window, DARK_THEME_ID).is_some());

        assert_eq!(cx.read(active_appearance), Appearance::Dark);
        assert!(
            cx.read(|cx| KitTheme::global(cx).mode.is_dark()),
            "the input fields and buttons turn dark too"
        );
        assert_eq!(saved(&settings).theme, Theme::Dark);

        cx.update(|cx| {
            apply_theme(
                Theme::Light,
                WindowMaterial::Opaque,
                AccentColor::Theme,
                WindowAppearance::Light,
                cx,
            )
        });
        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        assert_eq!(cx.read(active_appearance), Appearance::Dark);
    }

    #[gpui::test]
    fn choosing_blurred_saves_it_and_makes_the_shell_translucent(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        let shell_alpha = |cx: &TestAppContext| cx.read(|cx| palette(cx).page_background.a);
        let kit_alpha =
            |cx: &TestAppContext| cx.read(|cx| KitTheme::global(cx).tokens.background.a);
        assert!((shell_alpha(cx) - 1.0).abs() < f32::EPSILON);

        open_section(cx, &opened, SettingsSection::Appearance);
        assert!(click(cx, opened.window, BLURRED_MATERIAL_ID).is_some());

        assert_eq!(saved(&settings).window_material, WindowMaterial::Blurred);
        assert!(shell_alpha(cx) < 1.0, "the desktop shows through the shell");
        assert!(
            kit_alpha(cx).abs() < f32::EPSILON,
            "nothing paints under the shell"
        );

        assert!(click(cx, opened.window, OPAQUE_MATERIAL_ID).is_some());

        assert_eq!(saved(&settings).window_material, WindowMaterial::Opaque);
        assert!((shell_alpha(cx) - 1.0).abs() < f32::EPSILON);
        assert!((kit_alpha(cx) - 1.0).abs() < f32::EPSILON);
    }

    #[gpui::test]
    fn choosing_an_accent_colors_the_play_buttons_and_stays_readable(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        let accent = |cx: &TestAppContext| {
            cx.read(|cx| {
                let colors = palette(cx);
                (
                    colors.accent,
                    colors.on_accent,
                    colors.text,
                    KitTheme::global(cx).button_primary,
                )
            })
        };

        open_section(cx, &opened, SettingsSection::Appearance);
        assert!(click(cx, opened.window, swatch_id(Hue::Pink)).is_some());

        let (pink, label, _, primary) = accent(cx);
        assert_eq!(saved(&settings).accent, AccentColor::Swatch(Hue::Pink));
        assert_eq!(pink, hue_color(Hue::Pink));
        assert!(contrast(label, pink) >= READABLE_CONTRAST);
        assert_eq!(primary, Hsla::from(pink));

        assert!(click(cx, opened.window, ACCENT_THEME_ID).is_some());

        let (monochrome, _, text, _) = accent(cx);
        assert_eq!(saved(&settings).accent, AccentColor::Theme);
        assert_eq!(monochrome, text);
    }

    #[gpui::test]
    fn choosing_always_animates_even_when_the_system_reduces_motion(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        cx.update(|cx| cx.set_reduce_motion(true));

        open_section(cx, &opened, SettingsSection::Appearance);
        assert!(click(cx, opened.window, ALWAYS_ANIMATE_ID).is_some());

        assert_eq!(saved(&settings).motion, MotionPreference::Always);
        assert!(!cx.read(App::reduce_motion));

        assert!(click(cx, opened.window, REDUCED_MOTION_ID).is_some());

        assert_eq!(saved(&settings).motion, MotionPreference::Reduced);
        assert!(cx.read(App::reduce_motion));
    }

    #[gpui::test]
    fn typing_a_custom_color_saves_it_and_ignores_invalid_text(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        open_section(cx, &opened, SettingsSection::Appearance);
        let mut type_text = |text: &str| {
            let typed = cx.update_window(opened.window, |_, window, cx| {
                window.click(CUSTOM_ACCENT_INPUT_ID, cx);
                window.input(text, cx);
            });
            cx.run_until_parked();
            typed.is_ok()
        };

        assert!(type_text(PARTIAL_HEX));
        assert_eq!(saved(&settings).accent, AccentColor::Theme);

        assert!(type_text(HEX_REST));
        assert_eq!(
            saved(&settings).accent.to_string(),
            format!("{PARTIAL_HEX}{HEX_REST}")
        );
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
    fn the_startup_volume_is_saved_and_applied_to_the_next_session(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        open_section(cx, &opened, SettingsSection::Playback);

        let dragged = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            let track = window
                .within(STARTUP_VOLUME_ID)
                .find(SLIDER_TRACK_ID)
                .bounds();
            let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
            window.pointer_down(target, MouseButton::Left, cx);
            window.pointer_up(target, MouseButton::Left, cx);
        });
        assert!(dragged.is_ok(), "the volume slider can be dragged");
        cx.run_until_parked();

        let half = Volume::try_from(HALF_VOLUME).ok();
        assert_eq!(Some(saved(&settings).volume), half);

        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        let Some(restarted) = restarted else { return };
        assert_eq!(
            restarted.connector.player.commands().first(),
            half.map(Command::SetVolume).as_ref()
        );
    }

    #[gpui::test]
    fn adjusting_the_player_bar_volume_is_saved_for_the_next_session(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, card_id(0)).is_some());
        assert!(click(cx, opened.window, track_id(0)).is_some());
        let Ok(first_track) = TrackId::try_from(FIRST_TRACK) else {
            return;
        };
        opened
            .connector
            .emit(PlaybackEvent::TrackStarted(first_track));
        cx.executor().advance_clock(EVENT_POLL_INTERVAL);
        cx.run_until_parked();

        let dragged = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            let track = window.within(VOLUME_ID).find(SLIDER_TRACK_ID).bounds();
            let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
            window.pointer_down(target, MouseButton::Left, cx);
            window.pointer_up(target, MouseButton::Left, cx);
        });
        assert!(dragged.is_ok(), "the player bar volume slider drags");
        cx.run_until_parked();

        let half = Volume::try_from(HALF_VOLUME).ok();
        assert_eq!(Some(saved(&settings).volume), half);

        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        let Some(restarted) = restarted else { return };
        assert_eq!(
            restarted.connector.player.commands().first(),
            half.map(Command::SetVolume).as_ref()
        );
    }

    #[gpui::test]
    fn volume_normalization_is_saved_sent_to_the_engine_and_restored(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        open_section(cx, &opened, SettingsSection::Playback);

        assert!(click(cx, opened.window, TRACK_NORMALIZATION_ID).is_some());
        let dragged = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            let track = window.within(PREAMP_ID).find(SLIDER_TRACK_ID).bounds();
            let target = point(
                track.left() + track.size.width * THREE_QUARTERS,
                track.center().y,
            );
            window.pointer_down(target, MouseButton::Left, cx);
            window.pointer_up(target, MouseButton::Left, cx);
        });
        assert!(dragged.is_ok(), "the preamp slider can be dragged");
        cx.run_until_parked();

        let chosen = saved(&settings).normalization;
        assert_eq!(chosen.mode, NormalizationMode::Track);
        assert!((chosen.preamp.value() - PREAMP_AT_THREE_QUARTERS).abs() < f32::EPSILON);
        assert_eq!(
            opened.connector.player.commands().last(),
            Some(&Command::SetNormalization(chosen))
        );

        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        let Some(restarted) = restarted else { return };
        assert!(
            restarted
                .connector
                .player
                .commands()
                .contains(&Command::SetNormalization(chosen))
        );

        open_section(cx, &restarted, SettingsSection::Playback);
        assert!(click(cx, restarted.window, NORMALIZATION_OFF_ID).is_some());

        assert_eq!(saved(&settings).normalization.mode, NormalizationMode::Off);
        assert_eq!(
            restarted.connector.player.commands().last(),
            Some(&Command::SetNormalization(Normalization {
                mode: NormalizationMode::Off,
                ..chosen
            }))
        );
    }

    #[gpui::test]
    fn the_streaming_quality_is_saved_sent_to_the_engine_and_restored(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        let opus = StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Opus,
        };
        let mp3 = StreamQuality::Capped {
            bitrate: Bitrate::KBPS_128,
            format: StreamFormat::Mp3,
        };
        open_section(cx, &opened, SettingsSection::Playback);

        assert!(click(cx, opened.window, CAP_128_ID).is_some());
        assert_eq!(saved(&settings).stream_quality, opus);
        assert!(click(cx, opened.window, MP3_FORMAT_ID).is_some());
        assert_eq!(saved(&settings).stream_quality, mp3);

        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        let Some(restarted) = restarted else { return };
        assert!(
            restarted
                .connector
                .player
                .commands()
                .contains(&Command::SetStreamQuality(mp3))
        );

        open_section(cx, &restarted, SettingsSection::Playback);
        assert!(click(cx, restarted.window, ORIGINAL_QUALITY_ID).is_some());

        assert_eq!(saved(&settings).stream_quality, StreamQuality::Original);
        assert_eq!(
            restarted.connector.player.commands().last(),
            Some(&Command::SetStreamQuality(StreamQuality::Original))
        );
        assert_eq!(
            opened.connector.player.commands().last(),
            Some(&Command::SetStreamQuality(mp3))
        );
    }

    #[gpui::test]
    fn remembered_shuffle_and_repeat_are_restored_on_the_next_session(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = open(cx, &settings);
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(click(cx, opened.window, card_id(0)).is_some());
        assert!(click(cx, opened.window, track_id(0)).is_some());
        let first = TrackId::try_from(FIRST_TRACK);
        assert!(first.is_ok(), "the first track id is valid");
        let Ok(first) = first else { return };
        opened.connector.emit(PlaybackEvent::TrackStarted(first));
        cx.executor().advance_clock(EVENT_POLL_INTERVAL);
        cx.run_until_parked();

        open_section(cx, &opened, SettingsSection::Playback);
        assert!(click(cx, opened.window, REMEMBER_MODES_ID).is_some());
        assert!(click(cx, opened.window, SHUFFLE_ID).is_some());
        assert!(click(cx, opened.window, REPEAT_ID).is_some());

        assert_eq!(saved(&settings).mode_memory, ModeMemory::Remember);
        assert_eq!(saved(&settings).shuffle, ShuffleMode::On);
        assert_eq!(saved(&settings).repeat, RepeatMode::All);

        let restarted = open(cx, &settings);
        assert!(restarted.is_some(), "the library opens again");
        let Some(restarted) = restarted else { return };
        let modes = cx.read(|cx| {
            restarted
                .shell
                .read(cx)
                .player_bar()
                .map(|bar| bar.read(cx).modes())
        });
        assert_eq!(
            modes,
            Some(ModesChanged {
                shuffle: ShuffleMode::On,
                repeat: RepeatMode::All,
            })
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
}
