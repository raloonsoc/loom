use std::sync::Arc;

use loom_domain::{MotionPreference, Settings};

use super::screen::Page;
use super::{LibraryContent, Screen, Shell};
use crate::{ActiveTheme, Appearance};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SettingsSection {
    #[default]
    General,
    Library,
    Servers,
    Playback,
    Shortcuts,
    Appearance,
}

impl SettingsSection {
    pub const ALL: [Self; 6] = [
        Self::General,
        Self::Library,
        Self::Servers,
        Self::Playback,
        Self::Shortcuts,
        Self::Appearance,
    ];

    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Library => "Library",
            Self::Servers => "Servers",
            Self::Playback => "Playback",
            Self::Shortcuts => "Shortcuts",
            Self::Appearance => "Appearance",
        }
    }

    #[must_use]
    pub const fn entry_id(self) -> &'static str {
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

    pub fn open_settings(&mut self, section: SettingsSection) {
        let Screen::Library { page, content, .. } = &mut self.screen else {
            return;
        };
        let changed = *page != Page::Settings(section);
        if changed && let LibraryContent::Ready(browser) = content {
            browser.open_settings(section);
        }
        *page = Page::Settings(section);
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
