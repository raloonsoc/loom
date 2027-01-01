mod albums;
mod artists;
mod file;
mod fingerprint;
mod lists;
mod pages;
mod playlists;
mod songs;
mod texts;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::fs;
use std::path::PathBuf;

use loom_domain::{
    Album, AlbumId, AlbumSort, Artist, ArtistId, Dated, Favorite, HomeShelf, LibraryCopy,
    MusicFolderId, Playlist, Rating, ServerFeature, ServerId,
};
use rusqlite::{Connection, params};

use self::file::{is_damaged, open_file, prepare, remove_file};
use self::fingerprint::fingerprint;
use self::lists::{ListKey, ListKind, ListRow};
use crate::error::{CacheError, InvalidRow};

const FEATURE_SEPARATOR: &str = ",";
const ONLY_EDITION: &str = "";
const DELETE_SERVER: &str = "DELETE FROM lists WHERE server_id = ?1";
const DELETE_SONGS: &str = "DELETE FROM songs WHERE server_id = ?1";
const FORGET_FINGERPRINTS: &str = "UPDATE lists SET fingerprint = NULL WHERE server_id = ?1";
const SET_ALBUM_FAVORITE: &str = "UPDATE albums SET favorite = ?3 WHERE id = ?2 \
     AND list_id IN (SELECT id FROM lists WHERE server_id = ?1)";
const SET_ARTIST_FAVORITE: &str = "UPDATE artists SET favorite = ?3 WHERE id = ?2 \
     AND list_id IN (SELECT id FROM lists WHERE server_id = ?1)";
const SET_ALBUM_RATING: &str = "UPDATE albums SET rating = ?3 WHERE id = ?2 \
     AND list_id IN (SELECT id FROM lists WHERE server_id = ?1)";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryScope {
    pub server: ServerId,
    pub folder: Option<MusicFolderId>,
}

pub struct LibraryStore {
    path: Option<PathBuf>,
    connection: Connection,
    signed_out: HashSet<ServerId>,
}

impl LibraryStore {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the file can neither be opened nor created
    /// again.
    #[tracing::instrument(skip_all)]
    pub fn open(path: PathBuf) -> Result<Self, CacheError> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(CacheError::LibraryCopy)?;
        }
        let connection = match open_file(&path) {
            Ok(connection) => connection,
            Err(error) => {
                tracing::warn!(%error, "starting the library copy again");
                remove_file(&path)?;
                open_file(&path)?
            }
        };
        Ok(Self {
            path: Some(path),
            connection,
            signed_out: HashSet::new(),
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the copy cannot be created in memory.
    pub fn open_in_memory() -> Result<Self, CacheError> {
        Ok(Self {
            path: None,
            connection: prepare(Connection::open_in_memory()?)?,
            signed_out: HashSet::new(),
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the copy cannot be read.
    pub fn has_albums(&mut self, scope: &LibraryScope) -> Result<bool, CacheError> {
        self.attempt(|connection| {
            Ok(lists::find(connection, &ListKey::in_folder(scope, ListKind::Albums))?.is_some())
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the copy cannot be read or a stored row is
    /// invalid.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server))]
    pub fn load(
        &mut self,
        scope: &LibraryScope,
        sort: AlbumSort,
    ) -> Result<LibraryCopy, CacheError> {
        self.attempt(|connection| {
            let find = |kind| lists::find(connection, &ListKey::in_folder(scope, kind));
            let albums = find(ListKind::Albums)?
                .filter(|list| list.edition == sort.to_string())
                .map(|list| albums::select(connection, list.id))
                .transpose()?;
            let artists = find(ListKind::Artists)?
                .map(|list| artists::select(connection, list.id))
                .transpose()?;
            let playlists = lists::find(
                connection,
                &ListKey::on_server(&scope.server, ListKind::Playlists),
            )?
            .map(|list| playlists::select(connection, list.id))
            .transpose()?;
            let mut shelves = HashMap::new();
            for shelf in HomeShelf::ALL {
                if let Some(list) = find(ListKind::Shelf(shelf))? {
                    shelves.insert(shelf, dated_albums(connection, &list)?);
                }
            }
            let featured = find(ListKind::Featured)?
                .map(|list| dated_albums(connection, &list))
                .transpose()?
                .and_then(|featured| {
                    Some(Dated {
                        day: featured.day,
                        value: featured.value.into_iter().next()?,
                    })
                });
            let offered = lists::find(
                connection,
                &ListKey::on_server(&scope.server, ListKind::Features),
            )?
            .map_or_else(HashSet::new, |list| offered_in(&list.edition));
            Ok(LibraryCopy {
                albums,
                artists,
                playlists,
                shelves,
                featured,
                offered,
            })
        })
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the albums cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server, albums = albums.len()))]
    pub fn save_albums(
        &mut self,
        scope: &LibraryScope,
        sort: AlbumSort,
        albums: &[Album],
    ) -> Result<(), CacheError> {
        let edition = sort.to_string();
        let key = ListKey::in_folder(scope, ListKind::Albums);
        self.save(&key, &edition, albums, albums::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the artists cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server, artists = artists.len()))]
    pub fn save_artists(
        &mut self,
        scope: &LibraryScope,
        artists: &[Artist],
    ) -> Result<(), CacheError> {
        let key = ListKey::in_folder(scope, ListKind::Artists);
        self.save(&key, ONLY_EDITION, artists, artists::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the playlists cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server, playlists = playlists.len()))]
    pub fn save_playlists(
        &mut self,
        server: &ServerId,
        playlists: &[Playlist],
    ) -> Result<(), CacheError> {
        let key = ListKey::on_server(server, ListKind::Playlists);
        self.save(&key, ONLY_EDITION, playlists, playlists::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when what the server offers cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn save_features(
        &mut self,
        server: &ServerId,
        features: &HashSet<ServerFeature>,
    ) -> Result<(), CacheError> {
        let names: Vec<&str> = ServerFeature::ALL
            .iter()
            .filter(|feature| features.contains(feature))
            .map(|feature| feature.name())
            .collect();
        let edition = names.join(FEATURE_SEPARATOR);
        let key = ListKey::on_server(server, ListKind::Features);
        self.save::<ServerFeature>(&key, &edition, &[], |_, _, _| Ok(()))
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the shelf cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server, shelf = home_shelf.name()))]
    pub fn save_shelf(
        &mut self,
        scope: &LibraryScope,
        home_shelf: HomeShelf,
        shown: &Dated<Vec<Album>>,
    ) -> Result<(), CacheError> {
        let day = shown.day.to_string();
        let key = ListKey::in_folder(scope, ListKind::Shelf(home_shelf));
        self.save(&key, &day, &shown.value, albums::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the album cannot be written.
    #[tracing::instrument(skip_all, fields(server_id = %scope.server))]
    pub fn save_featured(
        &mut self,
        scope: &LibraryScope,
        featured: &Dated<Album>,
    ) -> Result<(), CacheError> {
        let day = featured.day.to_string();
        let album = std::slice::from_ref(&featured.value);
        let key = ListKey::in_folder(scope, ListKind::Featured);
        self.save(&key, &day, album, albums::insert)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the favorite cannot be written.
    pub fn set_album_favorite(
        &mut self,
        server: &ServerId,
        album: &AlbumId,
        favorite: Favorite,
    ) -> Result<(), CacheError> {
        let starred = favorite == Favorite::Starred;
        self.change(server, SET_ALBUM_FAVORITE, album.as_ref(), starred)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the favorite cannot be written.
    pub fn set_artist_favorite(
        &mut self,
        server: &ServerId,
        artist: &ArtistId,
        favorite: Favorite,
    ) -> Result<(), CacheError> {
        let starred = favorite == Favorite::Starred;
        self.change(server, SET_ARTIST_FAVORITE, artist.as_ref(), starred)
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the rating cannot be written.
    pub fn set_album_rating(
        &mut self,
        server: &ServerId,
        album: &AlbumId,
        rating: Rating,
    ) -> Result<(), CacheError> {
        self.change(server, SET_ALBUM_RATING, album.as_ref(), u8::from(rating))
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when what is kept of the server cannot be
    /// deleted.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn forget(&mut self, server: &ServerId) -> Result<(), CacheError> {
        self.signed_out.insert(server.clone());
        self.attempt(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(DELETE_SERVER, [server.as_ref()])?;
            transaction.execute(DELETE_SONGS, [server.as_ref()])?;
            transaction.commit()?;
            Ok(())
        })
    }

    fn save<T: Debug>(
        &mut self,
        key: &ListKey<'_>,
        edition: &str,
        items: &[T],
        insert: fn(&Connection, i64, &[T]) -> Result<(), CacheError>,
    ) -> Result<(), CacheError> {
        if self.signed_out.contains(key.server) {
            return Ok(());
        }
        let fingerprint = fingerprint(edition, items);
        self.attempt(|connection| {
            let saved = lists::find(connection, key)?;
            if saved
                .as_ref()
                .is_some_and(|list| list.fingerprint.as_deref() == Some(&fingerprint))
            {
                return Ok(());
            }
            let transaction = connection.transaction()?;
            let list =
                lists::start_again(&transaction, key, saved.as_ref(), edition, &fingerprint)?;
            insert(&transaction, list, items)?;
            lists::tidy(&transaction, key, list)?;
            transaction.commit()?;
            Ok(())
        })
    }

    fn change(
        &mut self,
        server: &ServerId,
        update: &str,
        id: &str,
        value: impl rusqlite::ToSql,
    ) -> Result<(), CacheError> {
        self.attempt(|connection| {
            let transaction = connection.transaction()?;
            transaction.execute(update, params![server.as_ref(), id, value])?;
            transaction.execute(FORGET_FINGERPRINTS, [server.as_ref()])?;
            transaction.commit()?;
            Ok(())
        })
    }

    fn attempt<T>(
        &mut self,
        work: impl Fn(&mut Connection) -> Result<T, CacheError>,
    ) -> Result<T, CacheError> {
        match work(&mut self.connection) {
            Err(error) if is_damaged(&error) => {
                tracing::warn!(%error, "the library copy is damaged, starting it again");
                self.start_again()?;
                work(&mut self.connection)
            }
            result => result,
        }
    }

    fn start_again(&mut self) -> Result<(), CacheError> {
        self.connection = prepare(Connection::open_in_memory()?)?;
        if let Some(path) = &self.path {
            remove_file(path)?;
            self.connection = open_file(path)?;
        }
        Ok(())
    }
}

fn offered_in(edition: &str) -> HashSet<ServerFeature> {
    ServerFeature::ALL
        .into_iter()
        .filter(|feature| {
            edition
                .split(FEATURE_SEPARATOR)
                .any(|name| name == feature.name())
        })
        .collect()
}

fn dated_albums(connection: &Connection, list: &ListRow) -> Result<Dated<Vec<Album>>, CacheError> {
    Ok(Dated {
        day: list.edition.parse().map_err(|_| InvalidRow::Date)?,
        value: albums::select(connection, list.id)?,
    })
}
