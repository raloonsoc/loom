use std::io;
use std::path::PathBuf;
use std::time::Duration;

use loom_domain::{Lyrics, StartView, Theme, WindowMaterial};

use super::{FakeConnector, FakeLibrary};

pub const SETTLED: Duration = Duration::from_secs(2);
pub const RGBA_CHANNELS: usize = 4;
pub const GPUI: &str = "gpui";
pub const RUNE: &str = "rune";
pub const PAIRS: &str = "pairs";
pub const PNG: &str = "png";
pub const TREE: &str = "tree.txt";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Connect,
    Albums,
    Album,
    Artist,
    Playlist,
    Search,
    Queue,
    NowPlaying,
    Lyrics,
    Settings,
    Radio,
    Podcasts,
}

#[derive(Clone, Copy)]
pub struct Scene {
    pub name: &'static str,
    pub screen: Screen,
}

pub const CONNECT: Scene = Scene::new("connect", Screen::Connect);
pub const RADIO: Scene = Scene::new("radio", Screen::Radio);
pub const PODCASTS: Scene = Scene::new("podcasts", Screen::Podcasts);

pub const SCENES: &[Scene] = &[
    CONNECT,
    Scene::new("albums", Screen::Albums),
    Scene::new("album", Screen::Album),
    Scene::new("artist", Screen::Artist),
    Scene::new("playlist", Screen::Playlist),
    Scene::new("search", Screen::Search),
    Scene::new("queue", Screen::Queue),
    Scene::new("now-playing", Screen::NowPlaying),
    Scene::new("lyrics", Screen::Lyrics),
    Scene::new("settings", Screen::Settings),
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
            theme: self.appearance,
            window_material: WindowMaterial::Opaque,
            ..loom_domain::Settings::default()
        }
    }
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
/// Returns an error when the buffers differ in length or at any pixel.
pub fn compare_pixels(capture: Capture, first: &[u8], second: &[u8]) -> io::Result<()> {
    if first.len() != second.len() {
        return Err(io::Error::other(format!(
            "{}: pixel buffers differ in length ({} and {})",
            capture.name(),
            first.len(),
            second.len(),
        )));
    }
    if let Some(byte) = first.iter().zip(second).position(|(a, b)| a != b) {
        let pixel = byte / RGBA_CHANNELS;
        let width = usize::from(capture.width) * usize::from(capture.scale);
        return Err(io::Error::other(format!(
            "{}: pixel ({}, {}) differs",
            capture.name(),
            pixel % width,
            pixel / width,
        )));
    }
    Ok(())
}
