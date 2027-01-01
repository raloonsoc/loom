use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use loom_cache::{CacheError, LibraryScope, LibraryStore};
use loom_domain::{
    Album, AlbumCopy, AlbumSort, Artist, ArtistDetail, ArtistId, ArtistInfo, Dated, Favorite,
    HomeShelf, LibraryCopy, MusicFolderId, Playlist, PlaylistId, Rating, ServerFeature, ServerId,
    SongsCopy, Track,
};
use loom_subsonic::{StarTarget, SubsonicError};

use crate::music_library::MusicLibrary;

#[derive(Clone)]
pub struct KeptLibrary {
    store: Arc<Mutex<LibraryStore>>,
    server: ServerId,
}

impl KeptLibrary {
    #[must_use]
    pub fn new(store: Arc<Mutex<LibraryStore>>, server: ServerId) -> Self {
        Self { store, server }
    }

    #[must_use]
    pub fn has_albums(&self, folder: Option<MusicFolderId>) -> bool {
        self.store()
            .has_albums(&self.scope(folder))
            .inspect_err(|error| tracing::warn!(%error, "could not look for the library copy"))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn load(&self, folder: Option<MusicFolderId>, sort: AlbumSort) -> LibraryCopy {
        self.store()
            .load(&self.scope(folder), sort)
            .inspect_err(|error| tracing::warn!(%error, "could not read the library copy"))
            .unwrap_or_default()
    }

    #[must_use]
    pub(crate) fn load_songs(&self, folder: Option<MusicFolderId>) -> SongsCopy {
        self.store()
            .load_songs(&self.scope(folder))
            .inspect_err(|error| tracing::warn!(%error, "could not read the songs of the copy"))
            .unwrap_or_default()
    }

    pub(crate) fn keep_albums(
        &self,
        folder: Option<MusicFolderId>,
        sort: AlbumSort,
        albums: &[Album],
    ) {
        let scope = self.scope(folder);
        warn_if_lost(&self.store().save_albums(&scope, sort, albums));
    }

    pub(crate) fn keep_artists(&self, folder: Option<MusicFolderId>, artists: &[Artist]) {
        let scope = self.scope(folder);
        warn_if_lost(&self.store().save_artists(&scope, artists));
    }

    pub(crate) fn keep_playlists(&self, playlists: &[Playlist]) {
        warn_if_lost(&self.store().save_playlists(&self.server, playlists));
    }

    pub(crate) fn keep_features(&self, features: &HashSet<ServerFeature>) {
        warn_if_lost(&self.store().save_features(&self.server, features));
    }

    pub(crate) fn keep_shelf(
        &self,
        folder: Option<MusicFolderId>,
        home_shelf: HomeShelf,
        albums: &Dated<Vec<Album>>,
    ) {
        let scope = self.scope(folder);
        warn_if_lost(&self.store().save_shelf(&scope, home_shelf, albums));
    }

    pub(crate) fn keep_featured(&self, folder: Option<MusicFolderId>, featured: &Dated<Album>) {
        let scope = self.scope(folder);
        warn_if_lost(&self.store().save_featured(&scope, featured));
    }

    pub(crate) fn keep_songs(&self, folder: Option<MusicFolderId>, songs: &[Arc<Track>]) {
        let scope = self.scope(folder);
        warn_if_lost(&self.store().save_songs(&scope, songs));
    }

    pub(crate) fn keep_album(&self, shown: &AlbumCopy) {
        warn_if_lost(&self.store().save_album(&self.server, shown));
    }

    pub(crate) fn keep_playlist_songs(&self, playlist: &PlaylistId, songs: &[Arc<Track>]) {
        let kept = self
            .store()
            .save_playlist_songs(&self.server, playlist, songs);
        warn_if_lost(&kept);
    }

    pub(crate) fn keep_artist(&self, detail: &ArtistDetail) {
        warn_if_lost(&self.store().save_artist(&self.server, detail));
    }

    pub(crate) fn keep_artist_info(&self, artist: &ArtistId, info: &ArtistInfo) {
        let kept = self.store().save_artist_info(&self.server, artist, info);
        warn_if_lost(&kept);
    }

    pub(crate) fn keep_top_songs(&self, artist: &ArtistId, songs: &[Arc<Track>]) {
        let kept = self.store().save_top_songs(&self.server, artist, songs);
        warn_if_lost(&kept);
    }

    pub(crate) fn keep_favorite(&self, target: &StarTarget, favorite: Favorite) {
        let kept = match target {
            StarTarget::Album(album) => {
                self.store()
                    .set_album_favorite(&self.server, album, favorite)
            }
            StarTarget::Artist(artist) => {
                self.store()
                    .set_artist_favorite(&self.server, artist, favorite)
            }
            StarTarget::Track(track) => {
                self.store()
                    .set_track_favorite(&self.server, track, favorite)
            }
        };
        warn_if_lost(&kept);
    }

    pub(crate) fn keep_rating(&self, target: &StarTarget, rating: Rating) {
        let kept = match target {
            StarTarget::Album(album) => self.store().set_album_rating(&self.server, album, rating),
            StarTarget::Track(track) => self.store().set_track_rating(&self.server, track, rating),
            StarTarget::Artist(_) => return,
        };
        warn_if_lost(&kept);
    }

    fn scope(&self, folder: Option<MusicFolderId>) -> LibraryScope {
        LibraryScope {
            server: self.server.clone(),
            folder,
        }
    }

    fn store(&self) -> MutexGuard<'_, LibraryStore> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn warn_if_lost(kept: &Result<(), CacheError>) {
    if let Err(error) = kept {
        tracing::warn!(%error, "could not keep the library on this computer");
    }
}

pub(crate) fn from_one_folder<T>(
    library: &dyn MusicLibrary,
    fetch: impl FnOnce() -> Result<T, SubsonicError>,
    keep: impl FnOnce(Option<MusicFolderId>, &T),
) -> Result<T, SubsonicError> {
    let folder = library.music_folder();
    let fetched = fetch()?;
    if library.music_folder() == folder {
        keep(folder, &fetched);
    }
    Ok(fetched)
}
