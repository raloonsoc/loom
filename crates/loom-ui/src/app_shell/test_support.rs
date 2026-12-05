use std::collections::HashMap;
use std::error::Error;
use std::num::NonZeroU32;
use std::sync::{Arc, Mutex, PoisonError};

use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext, WindowOptions};
use loom_domain::{Album, AlbumId, CoverArtId, Credentials, Server, ServerId, ServerUrl};
use loom_subsonic::{Page, SubsonicError};

use super::AppShell;
use crate::keymap::bind_keys;
use crate::music_library::MusicLibrary;
use crate::server_connector::{ConnectError, ServerConnector, Session};

pub(super) const VALID_URL: &str = "https://music.example.com";
pub(super) const UNREACHABLE_URL: &str = "https://offline.example.com";
pub(super) const USERNAME: &str = "alice";
pub(super) const PASSWORD: &str = "correct horse";
pub(super) const WRONG_PASSWORD: &str = "wrong horse";
const SERVER_ID: &str = "server-1";
const DEFAULT_ALBUM_COUNT: usize = 3;
const ONE_PIXEL_PNG: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

pub(super) struct FakeLibrary {
    album_count: usize,
    cover_fetches: Mutex<HashMap<CoverArtId, usize>>,
}

impl FakeLibrary {
    pub(super) fn with_albums(album_count: usize) -> Self {
        Self {
            album_count,
            cover_fetches: Mutex::new(HashMap::new()),
        }
    }

    pub(super) fn cover_fetches(&self) -> HashMap<CoverArtId, usize> {
        self.cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    fn album(index: usize) -> Result<Album, SubsonicError> {
        Ok(Album {
            id: AlbumId::try_from(format!("album-{index}"))?,
            name: format!("Album {index:05}"),
            artist: Some(format!("Artist {index}")),
            artist_id: None,
            year: None,
            genre: None,
            track_count: None,
            duration: None,
            cover_art: Some(CoverArtId::try_from(format!("cover-{index}"))?),
        })
    }
}

impl Default for FakeLibrary {
    fn default() -> Self {
        Self::with_albums(DEFAULT_ALBUM_COUNT)
    }
}

impl MusicLibrary for FakeLibrary {
    fn albums(&self, page: Page) -> Result<Vec<Album>, SubsonicError> {
        let start = usize::try_from(page.offset())
            .unwrap_or(usize::MAX)
            .min(self.album_count);
        let end = start
            .saturating_add(usize::from(page.size()))
            .min(self.album_count);

        (start..end).map(Self::album).collect()
    }

    fn cover_art(&self, id: &CoverArtId, _size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
        *self
            .cover_fetches
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .entry(id.clone())
            .or_default() += 1;

        Ok(ONE_PIXEL_PNG.to_vec())
    }
}

#[derive(Default)]
pub(super) struct FakeConnector {
    attempts: Mutex<Vec<ServerUrl>>,
    pub(super) library: Arc<FakeLibrary>,
}

impl FakeConnector {
    pub(super) fn with_library(library: FakeLibrary) -> Self {
        Self {
            attempts: Mutex::default(),
            library: Arc::new(library),
        }
    }

    fn session(&self, server: Server) -> Session {
        Session {
            server,
            library: Arc::clone(&self.library) as Arc<dyn MusicLibrary>,
        }
    }

    pub(super) fn attempts(&self) -> Vec<ServerUrl> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl ServerConnector for FakeConnector {
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Session, ConnectError> {
        self.attempts
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.clone());

        if url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }
        if credentials.expose_password() != PASSWORD {
            return Err(ConnectError::WrongCredentials);
        }

        Ok(self.session(Server {
            id: ServerId::try_from(SERVER_ID).map_err(|_| ConnectError::NotSaved)?,
            url,
            username: credentials.username,
        }))
    }

    fn resume(&self, server: Server) -> Result<Session, ConnectError> {
        if server.url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }

        Ok(self.session(server))
    }
}

pub(super) fn saved_server() -> Result<Server, Box<dyn Error>> {
    Ok(Server {
        id: ServerId::try_from(SERVER_ID)?,
        url: ServerUrl::try_from(VALID_URL)?,
        username: USERNAME.to_owned(),
    })
}

pub(super) fn open_shell(
    cx: &mut TestAppContext,
    connector: Arc<FakeConnector>,
    saved_server: Option<Server>,
) -> gpui_kit::Result<(AnyWindowHandle, Entity<AppShell>)> {
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx)
    })?;
    cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| AppShell::new(connector, saved_server, window, cx))
        })
    })
}
