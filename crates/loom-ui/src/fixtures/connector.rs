use super::library::FakeLibrary;
use super::player::FakePlayer;
use super::stores::MemoryBacklog;
use super::stores::MemoryHistory;
use super::stores::MemoryLyricsIndex;
use super::stores::MemoryPlaylistCovers;
use super::stores::MemoryPlaylistSorts;
use crate::ConnectError;
use crate::KeptCovers;
use crate::KeptLibrary;
use crate::ListeningHistory;
use crate::LyricsIndex;
use crate::MusicLibrary;
use crate::Playback;
use crate::PlaybackControl;
use crate::PlaylistCovers;
use crate::PlaylistSorts;
use crate::ScrobbleBacklog;
use crate::ServerConnector;
use crate::ServerLink;
use crate::Session;
use loom_cache::{CacheError, CoverArtStore, LibraryStore};
use loom_domain::{
    CredentialKind, Credentials, LibraryCopy, PlaybackEvent, Server, ServerId, ServerUrl,
};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex, PoisonError, mpsc};

pub const VALID_URL: &str = "https://music.example.com";
pub const UNREACHABLE_URL: &str = "https://offline.example.com";
pub const USERNAME: &str = "alice";
pub const PASSWORD: &str = "correct horse";
pub const WRONG_PASSWORD: &str = "wrong horse";
pub const API_KEY: &str = "nd-9f8e7d6c5b4a";
pub const WRONG_API_KEY: &str = "nd-revoked";
pub const SERVER_ID: &str = "server-1";
pub(super) const REQUESTS_TO_CONNECT: usize = 2;

pub struct FakeConnector {
    attempts: Mutex<Vec<ServerUrl>>,
    pub library: Arc<FakeLibrary>,
    pub player: Arc<FakePlayer>,
    pub backlog: Arc<MemoryBacklog>,
    pub history: Arc<MemoryHistory>,
    pub lyrics: Arc<MemoryLyricsIndex>,
    pub playlist_covers: Arc<MemoryPlaylistCovers>,
    pub playlist_sorts: Arc<MemoryPlaylistSorts>,
    engine_events: Mutex<Option<Sender<PlaybackEvent>>>,
    forgotten: Mutex<Vec<Server>>,
    pub kept: Arc<Mutex<LibraryStore>>,
    artwork: Option<Arc<CoverArtStore>>,
}

impl Default for FakeConnector {
    fn default() -> Self {
        Self::with_library(FakeLibrary::default())
    }
}

/// # Panics
///
/// Panics if the system cannot open a database in memory.
#[must_use]
pub fn empty_copy() -> Arc<Mutex<LibraryStore>> {
    match LibraryStore::open_in_memory() {
        Ok(store) => Arc::new(Mutex::new(store)),
        Err(error) => unreachable!("a copy in memory is available: {error}"),
    }
}

impl FakeConnector {
    pub fn with_library(library: FakeLibrary) -> Self {
        Self {
            attempts: Mutex::default(),
            library: Arc::new(library),
            player: Arc::default(),
            backlog: Arc::default(),
            history: Arc::default(),
            lyrics: Arc::default(),
            playlist_covers: Arc::default(),
            playlist_sorts: Arc::default(),
            engine_events: Mutex::default(),
            forgotten: Mutex::default(),
            kept: empty_copy(),
            artwork: None,
        }
    }

    #[must_use]
    pub fn with_copy(mut self, kept: Arc<Mutex<LibraryStore>>) -> Self {
        self.kept = kept;
        self
    }

    #[must_use]
    pub fn with_artwork(mut self, artwork: Arc<CoverArtStore>) -> Self {
        self.artwork = Some(artwork);
        self
    }

    pub fn forgotten(&self) -> Vec<Server> {
        self.forgotten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// # Panics
    ///
    /// Panics if the fixture player has no listening event receiver.
    pub fn emit(&self, event: PlaybackEvent) {
        let sent = self
            .engine_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .map(|events| events.send(event));
        assert!(matches!(sent, Some(Ok(()))), "the player bar is listening");
    }

    fn kept(&self, server: &Server) -> KeptLibrary {
        KeptLibrary::new(Arc::clone(&self.kept), server.id.clone())
    }

    fn session(&self, server: Server, link: ServerLink) -> Session {
        self.library.set_music_folder(server.music_folder.clone());
        let (sender, events) = mpsc::channel();
        *self
            .engine_events
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(sender);
        Session {
            kept: self.kept(&server),
            covers: self
                .artwork
                .as_ref()
                .map(|store| KeptCovers::open(Arc::clone(store), server.id.clone())),
            copy: LibraryCopy::default(),
            link,
            server,
            library: Arc::clone(&self.library) as Arc<dyn MusicLibrary>,
            playback: Some(Playback {
                control: Arc::clone(&self.player) as Arc<dyn PlaybackControl>,
                events,
            }),
            backlog: Arc::clone(&self.backlog) as Arc<dyn ScrobbleBacklog>,
            history: Arc::clone(&self.history) as Arc<dyn ListeningHistory>,
            lyrics: Arc::clone(&self.lyrics) as Arc<dyn LyricsIndex>,
            playlist_covers: Arc::clone(&self.playlist_covers) as Arc<dyn PlaylistCovers>,
            playlist_sorts: Arc::clone(&self.playlist_sorts) as Arc<dyn PlaylistSorts>,
        }
    }

    pub fn attempts(&self) -> Vec<ServerUrl> {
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
        let credential_kind = CredentialKind::from(&credentials);
        let username = match credentials {
            Credentials::Password { username, password } if password.expose() == PASSWORD => {
                username
            }
            Credentials::Password { .. } => return Err(ConnectError::WrongCredentials),
            Credentials::ApiKey(key) if key.expose() == API_KEY => USERNAME.to_owned(),
            Credentials::ApiKey(_) => return Err(ConnectError::InvalidApiKey),
        };

        Ok(self.session(
            Server {
                id: ServerId::try_from(SERVER_ID).map_err(|_| ConnectError::NotSaved)?,
                url,
                username,
                credential_kind,
                music_folder: None,
            },
            ServerLink::Connected,
        ))
    }

    fn resume(&self, server: Server) -> Result<Session, ConnectError> {
        if server.url.as_str() != VALID_URL {
            return Err(ConnectError::Unreachable);
        }
        let kept = self.kept(&server);
        if kept.has_albums(server.music_folder.clone()) {
            return Ok(self.session(server, ServerLink::Connecting));
        }
        self.library.reach().map_err(ConnectError::from)?;

        Ok(self.session(server, ServerLink::Connected))
    }

    fn forget(&self, server: &Server) -> Result<(), CacheError> {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .forget(&server.id)?;
        self.forgotten
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(server.clone());
        Ok(())
    }
}
