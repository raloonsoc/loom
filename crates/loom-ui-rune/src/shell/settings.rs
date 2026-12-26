use std::sync::Arc;

use loom_domain::{MotionPreference, Settings};

use super::screen::Page;
use super::{PageScroll, Screen, Shell};
use crate::{ActiveTheme, Appearance};

const SCROLL_KEY_PREFIX: &str = "scroll-";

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

pub(super) fn section_scroll(section: SettingsSection) -> PageScroll {
    PageScroll::new(format!("{SCROLL_KEY_PREFIX}{}", section.entry_id()))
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
        self.close_album_sort_menu();
        self.close_action_menu();
        let Screen::Library { page, .. } = &mut self.screen else {
            return;
        };
        if *page != Page::Settings(section) {
            self.settings_scroll = section_scroll(section);
        }
        *page = Page::Settings(section);
        let now = self.wall_now.get();
        self.collapse_now_playing_at(now);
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

    pub(super) fn motion_reduced(&self) -> bool {
        self.motion_reduced.get()
    }
}
