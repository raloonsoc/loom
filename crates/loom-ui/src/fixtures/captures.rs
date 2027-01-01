use std::io;
use std::path::PathBuf;
use std::time::Duration;

use loom_domain::{AlbumLayout, AlbumSort, Lyrics, StartView, Theme, WindowMaterial};

use loom_subsonic::AlbumListType;

use super::{FakeConnector, FakeLibrary};

pub const SETTLED: Duration = Duration::from_secs(2);
pub const RGBA_CHANNELS: usize = 4;
const ROUNDING_LEVELS: u8 = 1;
pub const RUNE: &str = "rune";
pub const PNG: &str = "png";
pub const TREE: &str = "tree.txt";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Albums,
    AlbumsList,
    Home,
    Album,
    Artist,
    Playlist,
    Search,
    PlayerBar,
    Queue,
    NowPlaying,
    Lyrics,
    Settings,
    SettingsGeneral,
    SettingsLibrary,
    SettingsPlayback,
    SettingsServers,
    SettingsShortcuts,
    SettingsUpdates,
    Favorites,
    Folders,
    Radio,
    Podcasts,
}

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    pub screen: Screen,
}

pub const CONNECT: Scene = Scene::new("connect", Screen::Connect);
pub const ALBUMS: Scene = Scene::new("albums", Screen::Albums);
pub const ALBUMS_LIST: Scene = Scene::new("albums-list", Screen::AlbumsList);
pub const LISTEN_NOW: Scene = Scene::new("listen-now", Screen::Home);
pub const ARTIST: Scene = Scene::new("artist", Screen::Artist);
pub const FAVORITES: Scene = Scene::new("favorites", Screen::Favorites);
pub const FOLDERS: Scene = Scene::new("folders", Screen::Folders);
pub const PLAYLIST: Scene = Scene::new("playlist", Screen::Playlist);
pub const RADIO: Scene = Scene::new("radio", Screen::Radio);
pub const PODCASTS: Scene = Scene::new("podcasts", Screen::Podcasts);

pub const PLAYER_BAR: Scene = Scene::new("player-bar", Screen::PlayerBar);
pub const SETTINGS: Scene = Scene::new("settings", Screen::Settings);
pub const SETTINGS_GENERAL: Scene = Scene::new("settings-general", Screen::SettingsGeneral);
pub const SETTINGS_LIBRARY: Scene = Scene::new("settings-library", Screen::SettingsLibrary);
pub const SETTINGS_PLAYBACK: Scene = Scene::new("settings-playback", Screen::SettingsPlayback);
pub const SETTINGS_SERVERS: Scene = Scene::new("settings-servers", Screen::SettingsServers);
pub const SETTINGS_SHORTCUTS: Scene = Scene::new("settings-shortcuts", Screen::SettingsShortcuts);

pub const SETTINGS_UPDATES: Scene = Scene::new("settings-updates", Screen::SettingsUpdates);

pub const SCENES: &[Scene] = &[
    CONNECT,
    PLAYER_BAR,
    ALBUMS,
    ALBUMS_LIST,
    LISTEN_NOW,
    Scene::new("album", Screen::Album),
    ARTIST,
    PLAYLIST,
    Scene::new("search", Screen::Search),
    Scene::new("queue", Screen::Queue),
    Scene::new("now-playing", Screen::NowPlaying),
    Scene::new("lyrics", Screen::Lyrics),
    SETTINGS,
    SETTINGS_GENERAL,
    SETTINGS_LIBRARY,
    SETTINGS_PLAYBACK,
    SETTINGS_SERVERS,
    SETTINGS_SHORTCUTS,
    SETTINGS_UPDATES,
    FAVORITES,
    FOLDERS,
    RADIO,
    PODCASTS,
];

impl Scene {
    const fn new(name: &'static str, screen: Screen) -> Self {
        Self { name, screen }
    }
}

#[derive(Clone, Copy)]
pub struct Capture {
    pub scene: Scene,
    pub appearance: Theme,
    pub width: u16,
    pub height: u16,
    pub scale: u16,
}

impl Capture {
    const WIDTH: u16 = 1280;
    const HEIGHT: u16 = 800;
    const SCALE: u16 = 2;

    pub fn all() -> impl Iterator<Item = Self> {
        SCENES.iter().flat_map(|&scene| {
            [Theme::Light, Theme::Dark].map(|appearance| Self {
                scene,
                appearance,
                width: Self::WIDTH,
                height: Self::HEIGHT,
                scale: Self::SCALE,
            })
        })
    }

    #[must_use]
    pub fn name(self) -> String {
        let mode = match self.appearance {
            Theme::Light => "light",
            Theme::Dark => "dark",
            Theme::System => "system",
        };
        format!("{}-{mode}", self.scene.name)
    }

    #[must_use]
    pub fn dimensions(self) -> (u32, u32) {
        (
            u32::from(self.width) * u32::from(self.scale),
            u32::from(self.height) * u32::from(self.scale),
        )
    }

    #[must_use]
    pub fn path(self, folder: &str, extension: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("target")
            .join("captures")
            .join(folder)
            .join(format!("{}.{extension}", self.name()))
    }

    #[must_use]
    pub fn settings(self) -> loom_domain::Settings {
        loom_domain::Settings {
            start_view: StartView::Albums,
            album_layout: if self.scene.screen == Screen::AlbumsList {
                AlbumLayout::List
            } else {
                AlbumLayout::Grid
            },
            theme: self.appearance,
            window_material: WindowMaterial::Opaque,
            ..loom_domain::Settings::default()
        }
    }
}

pub const ALBUM_SCROLL_OFFSET: f32 = 137.5;

#[must_use]
pub fn album_order_cases() -> [(AlbumSort, AlbumListType, [usize; 3]); 5] {
    [
        (
            AlbumSort::Title,
            AlbumListType::AlphabeticalByName,
            [0, 1, 2],
        ),
        (
            AlbumSort::Artist,
            AlbumListType::AlphabeticalByArtist,
            [1, 0, 2],
        ),
        (AlbumSort::RecentlyAdded, AlbumListType::Newest, [2, 0, 1]),
        (AlbumSort::MostPlayed, AlbumListType::Frequent, [1, 2, 0]),
        (AlbumSort::RecentlyPlayed, AlbumListType::Recent, [2, 1, 0]),
    ]
}

pub fn library_with_album_orders() -> FakeLibrary {
    let orders = album_order_cases()
        .into_iter()
        .map(|(_, request, indices)| (request, Vec::from(indices)))
        .collect();
    FakeLibrary::default().with_album_orders(orders)
}

const LYRICS: &str = "The evening folds into blue\nStreetlights echo on the avenue\nWe watch the windows catch the sun\nAnd leave the long way home undone";

#[must_use]
pub fn connector() -> FakeConnector {
    FakeConnector::with_library(
        FakeLibrary::with_lyrics(Lyrics::Plain(LYRICS.into())).with_capture_covers(),
    )
}

/// # Errors
///
/// Returns an error when the buffers differ in length or by more than one level
/// at any pixel.
pub fn compare_pixels(capture: Capture, first: &[u8], second: &[u8]) -> io::Result<()> {
    if first.len() != second.len() {
        return Err(io::Error::other(format!(
            "{}: pixel buffers differ in length ({} and {})",
            capture.name(),
            first.len(),
            second.len(),
        )));
    }
    let differences: Vec<(usize, u8)> = first
        .chunks(RGBA_CHANNELS)
        .zip(second.chunks(RGBA_CHANNELS))
        .map(|(one, other)| {
            let levels = one.iter().zip(other).map(|(a, b)| a.abs_diff(*b));
            levels.max().unwrap_or_default()
        })
        .enumerate()
        .filter(|&(_, levels)| levels > ROUNDING_LEVELS)
        .collect();
    if let Some((pixel, _)) = differences.first() {
        let width = usize::from(capture.width) * usize::from(capture.scale);
        let largest = differences.iter().map(|&(_, levels)| levels).max();
        return Err(io::Error::other(format!(
            "{}: {} pixels differ by up to {} levels, the first at ({}, {})",
            capture.name(),
            differences.len(),
            largest.unwrap_or_default(),
            pixel % width,
            pixel / width,
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: [u8; 8] = [10, 20, 30, 255, 40, 50, 60, 255];

    fn compare(second: &[u8]) -> Option<String> {
        let capture = Capture::all().next()?;
        let error = compare_pixels(capture, &FIRST, second).err()?;
        Some(error.to_string())
    }

    #[test]
    fn a_rounding_of_the_graphics_card_is_not_a_difference() {
        assert_eq!(compare(&FIRST), None);
        assert_eq!(compare(&[11, 20, 29, 255, 40, 50, 60, 255]), None);
    }

    #[test]
    fn a_difference_says_where_it_starts_and_how_large_it_is() {
        let message = compare(&[11, 20, 30, 255, 40, 57, 58, 255]).unwrap_or_default();

        assert!(message.contains("1 pixels differ"), "{message}");
        assert!(message.contains("up to 7 levels"), "{message}");
        assert!(message.contains("the first at (1, 0)"), "{message}");
    }
}
