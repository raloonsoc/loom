use std::sync::{Arc, Mutex, PoisonError};

use loom_audio::{Codecs, DeviceOutput, Engine, EngineOptions, system_player};
use loom_cache::{
    CacheError, CoverArtStore, Database, LibraryStore, PasswordStore, PlaylistCoverStore,
    PlaylistSortStore,
};
use loom_domain::{CredentialKind, Credentials, LibraryCopy, Server, ServerUrl};
use loom_subsonic::SubsonicClient;

use super::track_source::SubsonicTrackSource;
use super::{ConnectError, ServerConnector, ServerLink, Session};
use crate::kept_covers::KeptCovers;
use crate::kept_library::KeptLibrary;
use crate::listening_history::ServerHistory;
use crate::lyrics_index::ServerLyricsIndex;
use crate::playback::Playback;
use crate::playlist_covers::ServerPlaylistCovers;
use crate::playlist_sorts::ServerPlaylistSorts;
use crate::scrobble_backlog::ServerBacklog;

pub struct SubsonicConnector {
    database: Arc<Mutex<Database>>,
    passwords: PasswordStore,
    playlist_covers: Arc<PlaylistCoverStore>,
    playlist_sorts: Arc<PlaylistSortStore>,
    library: Arc<Mutex<LibraryStore>>,
    artwork: Arc<CoverArtStore>,
}

impl SubsonicConnector {
    #[must_use]
    pub fn new(
        database: Arc<Mutex<Database>>,
        passwords: PasswordStore,
        (playlist_covers, playlist_sorts): (Arc<PlaylistCoverStore>, Arc<PlaylistSortStore>),
        (library, artwork): (Arc<Mutex<LibraryStore>>, Arc<CoverArtStore>),
    ) -> Self {
        Self {
            database,
            passwords,
            playlist_covers,
            playlist_sorts,
            library,
            artwork,
        }
    }

    fn save(
        &self,
        url: &ServerUrl,
        username: &str,
        credentials: &Credentials,
    ) -> Result<Server, CacheError> {
        let database = self.database.lock().unwrap_or_else(PoisonError::into_inner);
        let server = database.add_server(url, username, CredentialKind::from(credentials))?;

        if let Err(error) = self.passwords.save(&server.id, credentials) {
            database.remove_server(&server.id)?;
            return Err(error);
        }

        Ok(server)
    }

    fn session(&self, server: Server, client: SubsonicClient, link: ServerLink) -> Session {
        client.set_music_folder(server.music_folder.clone());
        let backlog = ServerBacklog::new(Arc::clone(&self.database), server.id.clone());
        let history = ServerHistory::new(Arc::clone(&self.database), server.id.clone());
        let lyrics = ServerLyricsIndex::new(Arc::clone(&self.database), server.id.clone());
        let covers =
            ServerPlaylistCovers::new(Arc::clone(&self.playlist_covers), server.id.clone());
        let sorts = ServerPlaylistSorts::new(Arc::clone(&self.playlist_sorts), server.id.clone());
        let kept = KeptLibrary::new(Arc::clone(&self.library), server.id.clone());
        let artwork = KeptCovers::open(Arc::clone(&self.artwork), server.id.clone());
        session(
            server,
            client,
            (backlog, history, lyrics),
            (covers, sorts),
            (kept, artwork, link),
        )
    }
}

impl ServerConnector for SubsonicConnector {
    #[tracing::instrument(skip_all)]
    fn connect(&self, url: ServerUrl, credentials: Credentials) -> Result<Session, ConnectError> {
        let client = open_client(url.clone(), credentials.clone())?;
        let username = client.username().map_err(|error| {
            tracing::warn!(%error, "could not identify the connected user");
            ConnectError::from(error)
        })?;

        let server = self.save(&url, &username, &credentials).map_err(|error| {
            tracing::error!(%error, "could not save the connected server");
            ConnectError::NotSaved
        })?;

        tracing::info!(server_id = %server.id, "server connected and saved");
        Ok(self.session(server, client, ServerLink::Connected))
    }

    #[tracing::instrument(skip_all, fields(server_id = %server.id))]
    fn resume(&self, server: Server) -> Result<Session, ConnectError> {
        let credentials = self
            .passwords
            .load(&server)
            .map_err(|error| {
                tracing::error!(%error, "could not read the saved password");
                ConnectError::PasswordMissing
            })?
            .ok_or(ConnectError::PasswordMissing)?;
        let kept = KeptLibrary::new(Arc::clone(&self.library), server.id.clone());
        if kept.has_albums(server.music_folder.clone()) {
            let client = SubsonicClient::unconnected(server.url.clone(), credentials);
            return Ok(self.session(server, client, ServerLink::Connecting));
        }
        let client = open_client(server.url.clone(), credentials)?;

        tracing::info!("saved server connected");
        Ok(self.session(server, client, ServerLink::Connected))
    }

    #[tracing::instrument(skip_all, fields(server_id = %server.id))]
    fn forget(&self, server: &Server) -> Result<(), CacheError> {
        self.library
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .forget(&server.id)?;
        if let Err(error) = self.artwork.forget(&server.id) {
            tracing::warn!(%error, "could not delete the covers of the server");
        }
        self.passwords.delete(&server.id)?;
        self.database
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove_server(&server.id)?;
        tracing::info!("server forgotten");
        Ok(())
    }
}

fn open_client(url: ServerUrl, credentials: Credentials) -> Result<SubsonicClient, ConnectError> {
    SubsonicClient::connect(url, credentials).map_err(|error| {
        tracing::warn!(%error, "server connection failed");
        ConnectError::from(error)
    })
}

fn session(
    server: Server,
    client: SubsonicClient,
    (backlog, history, lyrics): (ServerBacklog, ServerHistory, ServerLyricsIndex),
    (playlist_covers, playlist_sorts): (ServerPlaylistCovers, ServerPlaylistSorts),
    (kept, artwork, link): (KeptLibrary, KeptCovers, ServerLink),
) -> Session {
    let client = Arc::new(client);
    let codecs = Arc::new(Codecs::default());
    let decodable = codecs.decodable();
    let playback = Engine::spawn_with(
        DeviceOutput::open,
        SubsonicTrackSource::new(Arc::clone(&client), decodable),
        codecs,
        EngineOptions {
            native: system_player(),
            ..EngineOptions::default()
        },
    )
    .map(|(engine, events)| Playback {
        control: Arc::new(engine),
        events,
    })
    .inspect_err(|error| tracing::error!(%error, "playback is unavailable"))
    .ok();

    Session {
        server,
        library: client,
        playback,
        backlog: Arc::new(backlog),
        history: Arc::new(history),
        lyrics: Arc::new(lyrics),
        playlist_covers: Arc::new(playlist_covers),
        playlist_sorts: Arc::new(playlist_sorts),
        kept,
        covers: Some(artwork),
        copy: LibraryCopy::default(),
        link,
    }
}
