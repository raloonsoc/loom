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
    volume: Entity<SliderState>,
    preamp: Entity<SliderState>,
    custom_accent: Entity<InputState>,
    pub(super) saving: Option<Task<()>>,
    _volume_changed: Subscription,
    _preamp_changed: Subscription,
    _custom_accent_typed: Subscription,
}

impl SettingsControls {
    pub(super) fn new(settings: Settings, window: &mut Window, cx: &mut Context<AppShell>) -> Self {
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(MAX_VOLUME_PERCENT)
                .step(1.0)
                .default_value(f32::from(settings.volume.percent()))
        });
        let volume_changed = cx.subscribe_in(
            &volume,
            window,
            |shell, _, event: &SliderEvent, window, cx| {
                shell.on_volume_setting(event, window, cx);
            },
        );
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
            volume,
            preamp,
            custom_accent,
            saving: None,
            _volume_changed: volume_changed,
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
        self.controls.volume.update(cx, |slider, cx| {
            slider.set_value(f32::from(volume.percent()), window, cx);
        });
    }

    fn on_volume_setting(
        &mut self,
        event: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (SliderEvent::Change(value) | SliderEvent::Release(value)) = event;
        let Some(volume) = volume_at(value.end()) else {
            return;
        };
        if let Some(bar) = self.player_bar().cloned() {
            bar.update(cx, |bar, cx| {
                bar.set_volume_from_settings(volume, window, cx);
            });
        }
        if matches!(event, SliderEvent::Release(_)) {
            self.change_settings(|settings| settings.volume = volume, cx);
        }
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
mod tests;
