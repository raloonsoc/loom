use std::sync::Arc;

use loom_domain::{
    AccentColor, Crossfade, HexColor, ModeMemory, MotionPreference, Normalization, Settings,
    SpatialAudio, StreamQuality,
};
use rune::{Cx, Tx};

use super::super::player_bar::{Player, tap_on_volume_limit, volume_at};
use super::super::{Page, Screen};
use super::{SettingsSection, Shell, section_scroll};
use crate::background::Change;
use crate::theme::GlassFinish;
use crate::window_material;
use crate::{ActiveTheme, Appearance, ContrastLevel};

const SIGN_OUT_TASK: &str = "loom-sign-out";

impl Shell {
    pub fn change_settings(&mut self, change: impl FnOnce(&mut Settings)) {
        let mut changed = self.settings;
        change(&mut changed);
        if changed == self.settings {
            return;
        }
        self.settings = changed;
        let store = Arc::clone(&self.settings_store);
        self.saves.push(move || {
            if let Err(error) = store.save(&changed) {
                tracing::warn!(%error, "could not save the settings");
            }
        });
    }

    pub fn open_settings(&mut self, section: SettingsSection, tx: &mut Tx) {
        self.close_sort_menu();
        self.close_action_menu();
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        if *page != Page::Settings(section) {
            self.settings_scroll = section_scroll(section);
        }
        *page = Page::Settings(section);
        self.set_confirming_history_deletion(false);
        self.collapse_now_playing(tx);
    }

    pub(crate) fn theme_for(&self, cx: &Cx<Self>) -> ActiveTheme {
        self.active_theme(
            cx.system_dark(),
            ContrastLevel::of_system(cx.system_contrast(), cx.system_increased_contrast()),
        )
        .with_finish(if cx.blur_allowed() {
            GlassFinish::Frosted
        } else {
            GlassFinish::Solid
        })
    }

    pub(crate) fn active_theme(&self, system_dark: bool, system: ContrastLevel) -> ActiveTheme {
        ActiveTheme::new(
            Appearance::resolve(self.settings.theme, system_dark),
            window_material::usable_material(self.settings.window_material),
            self.settings.accent,
            ContrastLevel::resolve(self.settings.contrast, system),
        )
    }

    pub(in crate::shell) fn reduces_motion(&self, system: bool) -> bool {
        match self.settings.motion {
            MotionPreference::System => system,
            MotionPreference::Always => false,
            MotionPreference::Reduced => true,
        }
    }

    pub(in crate::shell) fn motion_reduced(&self) -> bool {
        self.motion_reduced.get()
    }

    pub(super) fn change_look(&mut self, change: impl FnOnce(&mut Settings), tx: &mut Tx) {
        self.change_settings(change);
        let material = window_material::usable_material(self.settings.window_material);
        window_material::apply(material, tx);
    }

    pub(super) fn pick_accent(&mut self, accent: AccentColor, tx: &mut Tx) {
        if self.settings.accent != accent {
            self.change_look(|settings| settings.accent = accent, tx);
        }
    }

    pub(super) fn on_custom_accent_typed(&mut self, tx: &mut Tx) {
        if let Ok(color) = self
            .settings_ui
            .custom_accent
            .text
            .trim()
            .parse::<HexColor>()
        {
            self.pick_accent(AccentColor::Custom(color), tx);
        }
    }

    pub(super) fn on_settings_volume_slider(&mut self, value: f32, release: bool, tx: &mut Tx) {
        let volume = volume_at(value);
        let previous = self.heard_volume();
        self.settings_ui.volume_draft = (!release).then_some(value);
        if let Some(volume) = volume {
            tap_on_volume_limit(previous, volume, tx);
            self.set_volume_from_settings(volume);
            if release {
                self.change_settings(|settings| settings.volume = volume);
            }
        }
    }

    pub(super) fn set_normalization(&mut self, normalization: Normalization) {
        self.change_settings(|settings| settings.normalization = normalization);
        if let Some(player) = self.player() {
            player.set_normalization(normalization);
        }
    }

    pub(super) fn set_crossfade(&mut self, crossfade: Crossfade) {
        self.change_settings(|settings| settings.crossfade = crossfade);
        if let Some(player) = self.player() {
            player.set_crossfade(crossfade);
        }
    }

    pub(super) fn set_spatial_audio(&mut self, spatial_audio: SpatialAudio) {
        self.change_settings(|settings| settings.spatial_audio = spatial_audio);
        if let Some(player) = self.player() {
            player.set_spatial_audio(spatial_audio);
        }
    }

    pub(super) fn set_stream_quality(&mut self, quality: StreamQuality) {
        self.change_settings(|settings| settings.stream_quality = quality);
        if let Some(player) = self.player_mut() {
            player.set_stream_quality(quality);
        }
    }

    pub(super) fn set_mode_memory(&mut self, memory: ModeMemory) {
        let modes = self.player().map(Player::modes);
        self.change_settings(|settings| {
            settings.mode_memory = memory;
            if let Some((shuffle, repeat)) = modes {
                settings.shuffle = shuffle;
                settings.repeat = repeat;
            }
        });
    }

    pub(in crate::shell) fn sign_out(&mut self) {
        let Screen::Library { server, .. } = &self.screen else {
            return;
        };
        let owner_id = server.id.clone();
        let server = server.clone();
        let connector = Arc::clone(&self.connector);
        let background = self.background.clone();
        let scheduled = background.run(
            SIGN_OUT_TASK,
            move || connector.forget(&server),
            move |shell, result, _tx| {
                let matches_owner = matches!(
                    &shell.screen,
                    Screen::Library { server: current, .. } if current.id == owner_id
                );
                if !matches_owner {
                    return Change::Silent;
                }
                match result {
                    Ok(()) => {
                        shell.screen = Screen::Connect(Box::default());
                        Change::Visible
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not sign out of the server");
                        Change::Silent
                    }
                }
            },
        );
        match scheduled {
            Ok(task) => task.detach(),
            Err(error) => tracing::warn!(%error, "could not schedule the sign out"),
        }
    }
}
