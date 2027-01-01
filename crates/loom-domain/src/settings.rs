use std::fmt;
use std::str::FromStr;

use thiserror::Error;

use crate::accent::AccentColor;
use crate::crossfade::Crossfade;
use crate::listening::HistoryRecording;
use crate::panel_share::PanelShare;
use crate::playlist::PlaylistSort;
use crate::queue::{RepeatMode, ShuffleMode};
use crate::replay_gain::{Normalization, NormalizationMode};
use crate::spatial_audio::SpatialAudio;
use crate::stream_quality::StreamQuality;
use crate::volume::Volume;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Theme {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum StartView {
    #[default]
    Home,
    Albums,
    Artists,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AlbumSort {
    #[default]
    Title,
    Artist,
    RecentlyAdded,
    MostPlayed,
    RecentlyPlayed,
}

impl AlbumSort {
    pub const ALL: [Self; 5] = [
        Self::Title,
        Self::Artist,
        Self::RecentlyAdded,
        Self::MostPlayed,
        Self::RecentlyPlayed,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum AlbumLayout {
    #[default]
    Grid,
    List,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SidebarMode {
    #[default]
    Expanded,
    Compact,
}

impl SidebarMode {
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Expanded => Self::Compact,
            Self::Compact => Self::Expanded,
        }
    }

    #[must_use]
    pub const fn is_compact(self) -> bool {
        matches!(self, Self::Compact)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ModeMemory {
    #[default]
    Forget,
    Remember,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum WindowMaterial {
    #[default]
    Opaque,
    Blurred,
    Glass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ContrastPreference {
    #[default]
    System,
    Standard,
    Increased,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum MotionPreference {
    #[default]
    System,
    Always,
    Reduced,
}

impl WindowMaterial {
    #[must_use]
    pub const fn is_translucent(self) -> bool {
        !matches!(self, Self::Opaque)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum UpdateChannel {
    #[default]
    Stable,
    Nightly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Settings {
    pub theme: Theme,
    pub volume: Volume,
    pub mode_memory: ModeMemory,
    pub shuffle: ShuffleMode,
    pub repeat: RepeatMode,
    pub start_view: StartView,
    pub window_material: WindowMaterial,
    pub accent: AccentColor,
    pub motion: MotionPreference,
    pub album_sort: AlbumSort,
    pub album_layout: AlbumLayout,
    pub stream_quality: StreamQuality,
    pub normalization: Normalization,
    pub update_channel: UpdateChannel,
    pub spatial_audio: SpatialAudio,
    pub history_recording: HistoryRecording,
    pub sidebar: SidebarMode,
    pub contrast: ContrastPreference,
    pub now_playing_panel: Option<PanelShare>,
    pub crossfade: Crossfade,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("unknown setting value {0:?}")]
pub struct UnknownSetting(String);

impl UnknownSetting {
    pub(crate) fn new(text: &str) -> Self {
        Self(text.to_owned())
    }
}

trait StoredName: Sized + Copy + PartialEq + 'static {
    const NAMES: &'static [(Self, &'static str)];

    fn name(self) -> &'static str {
        Self::NAMES
            .iter()
            .find(|(value, _)| *value == self)
            .map_or("", |(_, name)| name)
    }

    fn parse(text: &str) -> Result<Self, UnknownSetting> {
        Self::NAMES
            .iter()
            .find(|(_, name)| *name == text)
            .map(|(value, _)| *value)
            .ok_or_else(|| UnknownSetting::new(text))
    }
}

impl StoredName for Theme {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Light, "light"),
        (Self::Dark, "dark"),
        (Self::System, "system"),
    ];
}

impl StoredName for WindowMaterial {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Opaque, "opaque"),
        (Self::Blurred, "blurred"),
        (Self::Glass, "glass"),
    ];
}

impl StoredName for ContrastPreference {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::System, "system"),
        (Self::Standard, "standard"),
        (Self::Increased, "increased"),
    ];
}

impl StoredName for MotionPreference {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::System, "system"),
        (Self::Always, "always"),
        (Self::Reduced, "reduced"),
    ];
}

impl StoredName for StartView {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Home, "home"),
        (Self::Albums, "albums"),
        (Self::Artists, "artists"),
    ];
}

impl StoredName for AlbumSort {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Title, "title"),
        (Self::Artist, "artist"),
        (Self::RecentlyAdded, "recently-added"),
        (Self::MostPlayed, "most-played"),
        (Self::RecentlyPlayed, "recently-played"),
    ];
}

impl StoredName for PlaylistSort {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::PlaylistOrder, "playlist-order"),
        (Self::NewestFirst, "newest-first"),
    ];
}

impl StoredName for SidebarMode {
    const NAMES: &'static [(Self, &'static str)] =
        &[(Self::Expanded, "expanded"), (Self::Compact, "compact")];
}

impl StoredName for AlbumLayout {
    const NAMES: &'static [(Self, &'static str)] = &[(Self::Grid, "grid"), (Self::List, "list")];
}

impl StoredName for NormalizationMode {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Off, "off"),
        (Self::Track, "track"),
        (Self::Album, "album"),
        (Self::Automatic, "automatic"),
    ];
}

impl StoredName for ModeMemory {
    const NAMES: &'static [(Self, &'static str)] =
        &[(Self::Forget, "forget"), (Self::Remember, "remember")];
}

impl StoredName for ShuffleMode {
    const NAMES: &'static [(Self, &'static str)] = &[(Self::Off, "off"), (Self::On, "on")];
}

impl StoredName for RepeatMode {
    const NAMES: &'static [(Self, &'static str)] =
        &[(Self::Off, "off"), (Self::All, "all"), (Self::One, "one")];
}

impl StoredName for UpdateChannel {
    const NAMES: &'static [(Self, &'static str)] =
        &[(Self::Stable, "stable"), (Self::Nightly, "nightly")];
}

impl StoredName for SpatialAudio {
    const NAMES: &'static [(Self, &'static str)] = &[
        (Self::Automatic, "automatic"),
        (Self::Always, "always"),
        (Self::Off, "off"),
    ];
}

impl StoredName for HistoryRecording {
    const NAMES: &'static [(Self, &'static str)] = &[(Self::On, "on"), (Self::Off, "off")];
}

macro_rules! stored_name_conversions {
    ($($kind:ty),+) => {$(
        impl fmt::Display for $kind {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.name())
            }
        }

        impl FromStr for $kind {
            type Err = UnknownSetting;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                Self::parse(text)
            }
        }
    )+};
}

stored_name_conversions!(
    Theme,
    StartView,
    ModeMemory,
    ShuffleMode,
    RepeatMode,
    WindowMaterial,
    MotionPreference,
    AlbumSort,
    AlbumLayout,
    NormalizationMode,
    UpdateChannel,
    SpatialAudio,
    HistoryRecording,
    SidebarMode,
    ContrastPreference,
    PlaylistSort
);

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trips<T>(values: &[T])
    where
        T: StoredName + fmt::Display + FromStr<Err = UnknownSetting> + fmt::Debug,
    {
        for value in values {
            assert_eq!(value.to_string().parse::<T>(), Ok(*value));
        }
    }

    #[test]
    fn every_setting_value_round_trips_through_its_stored_name() {
        round_trips(&[Theme::Light, Theme::Dark, Theme::System]);
        round_trips(&[StartView::Home, StartView::Albums, StartView::Artists]);
        round_trips(&[ModeMemory::Forget, ModeMemory::Remember]);
        round_trips(&AlbumSort::ALL);
        round_trips(&PlaylistSort::ALL);
        round_trips(&[AlbumLayout::Grid, AlbumLayout::List]);
        round_trips(&[ShuffleMode::Off, ShuffleMode::On]);
        round_trips(&[
            NormalizationMode::Off,
            NormalizationMode::Track,
            NormalizationMode::Album,
            NormalizationMode::Automatic,
        ]);
        round_trips(&[RepeatMode::Off, RepeatMode::All, RepeatMode::One]);
        round_trips(&[UpdateChannel::Stable, UpdateChannel::Nightly]);
        round_trips(&[HistoryRecording::On, HistoryRecording::Off]);
        round_trips(&[SidebarMode::Expanded, SidebarMode::Compact]);
        round_trips(&[
            ContrastPreference::System,
            ContrastPreference::Standard,
            ContrastPreference::Increased,
        ]);
        round_trips(&[
            SpatialAudio::Automatic,
            SpatialAudio::Always,
            SpatialAudio::Off,
        ]);
        round_trips(&[
            WindowMaterial::Opaque,
            WindowMaterial::Blurred,
            WindowMaterial::Glass,
        ]);
        round_trips(&[
            MotionPreference::System,
            MotionPreference::Always,
            MotionPreference::Reduced,
        ]);
    }

    #[test]
    fn toggling_the_sidebar_twice_restores_it() {
        assert_eq!(SidebarMode::Expanded.toggled(), SidebarMode::Compact);
        assert_eq!(SidebarMode::Compact.toggled(), SidebarMode::Expanded);
    }

    #[test]
    fn rejects_an_unknown_stored_name() {
        assert_eq!(
            "sepia".parse::<Theme>(),
            Err(UnknownSetting("sepia".to_owned()))
        );
    }

    #[test]
    fn defaults_follow_the_system_theme_at_full_volume() {
        let settings = Settings::default();

        assert_eq!(settings.theme, Theme::System);
        assert_eq!(settings.volume, Volume::FULL);
        assert_eq!(settings.mode_memory, ModeMemory::Forget);
        assert_eq!(settings.start_view, StartView::Home);
        assert_eq!(settings.window_material, WindowMaterial::Opaque);
        assert!(!settings.window_material.is_translucent());
        assert_eq!(settings.accent, AccentColor::Theme);
        assert_eq!(settings.motion, MotionPreference::System);
        assert_eq!(settings.album_sort, AlbumSort::Title);
        assert_eq!(settings.album_layout, AlbumLayout::Grid);
        assert_eq!(settings.stream_quality, StreamQuality::Original);
        assert_eq!(settings.normalization.mode, NormalizationMode::Off);
        assert_eq!(settings.update_channel, UpdateChannel::Stable);
        assert_eq!(settings.spatial_audio, SpatialAudio::Automatic);
        assert_eq!(settings.history_recording, HistoryRecording::On);
        assert_eq!(settings.now_playing_panel, None);
    }
}
