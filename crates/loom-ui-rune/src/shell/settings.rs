use std::sync::Arc;

use loom_domain::{MotionPreference, Settings};

use super::Shell;
use crate::{ActiveTheme, Appearance};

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

    pub(super) fn active_theme(&self, system_dark: bool) -> ActiveTheme {
        ActiveTheme::new(
            Appearance::resolve(self.settings.theme, system_dark),
            self.settings.window_material,
            self.settings.accent,
        )
    }

    pub(super) fn reduces_motion(&self, system: bool) -> bool {
        match self.settings.motion {
            MotionPreference::System => system,
            MotionPreference::Always => false,
            MotionPreference::Reduced => true,
        }
    }
}
