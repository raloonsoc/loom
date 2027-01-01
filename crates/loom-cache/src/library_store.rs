mod albums;
mod artists;
mod file;
mod fingerprint;
mod playlists;
mod texts;

#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::fmt::Debug;
use std::fs;
use std::path::PathBuf;

use loom_domain::{
    Album, AlbumId, AlbumSort, Artist, ArtistId, Dated, Favorite, HomeShelf, LibraryCopy,
    MusicFolderId, Playlist, Rating, ServerId,
};
use rusqlite::{Connection, OptionalExtension, params};

use self::file::{is_damaged, open_file, prepare, remove_file};
use self::fingerprint::fingerprint;
use crate::error::{CacheError, InvalidRow};

const EVERY_FOLDER: &str = "";
const ALBUMS: &str = "albums";
const ARTISTS: &str = "artists";
const PLAYLISTS: &str = "playlists";
const FEATURED: &str = "featured";
const SHELF_PREFIX: &str = "shelf-";
const ONLY_EDITION: &str = "";
const SELECT_LIST: &str = "SELECT id, edition, fingerprint FROM lists \
     WHERE server_id = ?1 AND music_folder = ?2 AND kind = ?3";
const DELETE_LIST: &str = "DELETE FROM lists WHERE id = ?1";
const INSERT_LIST: &str = "INSERT INTO lists \
     (server_id, music_folder, kind, edition, fingerprint) VALUES (?1, ?2, ?3, ?4, ?5)";
const DELETE_SERVER: &str = "DELETE FROM lists WHERE server_id = ?1";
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

impl LibraryScope {
    fn folder(&self) -> &str {
        self.folder.as_ref().map_or(EVERY_FOLDER, AsRef::as_ref)
    }
}

struct ListRow {
    id: i64,
    edition: String,
    fingerprint: Option<Vec<u8>>,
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
            Ok(find_list(connection, &scope.server, scope.folder(), ALBUMS)?.is_some())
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
            let find = |kind: &str| find_list(connection, &scope.server, scope.folder(), kind);
            let albums = find(ALBUMS)?
                .filter(|list| list.edition == sort.to_string())
                .map(|list| albums::select(connection, list.id))
                .transpose()?;
            let artists = find(ARTISTS)?
                .map(|list| artists::select(connection, list.id))
                .transpose()?;
            let playlists = find_list(connection, &scope.server, EVERY_FOLDER, PLAYLISTS)?
                .map(|list| playlists::select(connection, list.id))
                .transpose()?;
            let mut shelves = HashMap::new();
            for shelf in HomeShelf::ALL {
                if let Some(list) = find(&shelf_kind(shelf))? {
                    shelves.insert(shelf, dated_albums(connection, &list)?);
                }
            }
            let featured = find(FEATURED)?
                .map(|list| dated_albums(connection, &list))
                .transpose()?
                .and_then(|featured| {
                    Some(Dated {
                        day: featured.day,
                        value: featured.value.into_iter().next()?,
                    })
                });
            Ok(LibraryCopy {
                albums,
                artists,
                playlists,
                shelves,
                featured,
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
        self.save(scope, ALBUMS, &edition, albums, albums::insert)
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
        self.save(scope, ARTISTS, ONLY_EDITION, artists, artists::insert)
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
        let scope = LibraryScope {
            server: server.clone(),
            folder: None,
        };
        self.save(
            &scope,
            PLAYLISTS,
            ONLY_EDITION,
            playlists,
            playlists::insert,
        )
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
        self.save(
            scope,
            &shelf_kind(home_shelf),
            &day,
            &shown.value,
            albums::insert,
        )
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
        self.save(scope, FEATURED, &day, album, albums::insert)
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
            connection.execute(DELETE_SERVER, [server.as_ref()])?;
            Ok(())
        })
    }

    fn save<T: Debug>(
        &mut self,
        scope: &LibraryScope,
        kind: &str,
        edition: &str,
        items: &[T],
        insert: fn(&Connection, i64, &[T]) -> Result<(), CacheError>,
    ) -> Result<(), CacheError> {
        if self.signed_out.contains(&scope.server) {
            return Ok(());
        }
        let fingerprint = fingerprint(edition, items);
        self.attempt(|connection| {
            let saved = find_list(connection, &scope.server, scope.folder(), kind)?;
            if saved
                .as_ref()
                .is_some_and(|list| list.fingerprint.as_deref() == Some(&fingerprint))
            {
                return Ok(());
            }
            let transaction = connection.transaction()?;
            if let Some(list) = saved {
                transaction.execute(DELETE_LIST, [list.id])?;
            }
            transaction.execute(
                INSERT_LIST,
                params![
                    scope.server.as_ref(),
                    scope.folder(),
                    kind,
                    edition,
                    fingerprint.as_slice(),
                ],
            )?;
            insert(&transaction, transaction.last_insert_rowid(), items)?;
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

fn find_list(
    connection: &Connection,
    server: &ServerId,
    folder: &str,
    kind: &str,
) -> Result<Option<ListRow>, CacheError> {
    Ok(connection
        .prepare_cached(SELECT_LIST)?
        .query_row([server.as_ref(), folder, kind], |row| {
            Ok(ListRow {
                id: row.get(0)?,
                edition: row.get(1)?,
                fingerprint: row.get(2)?,
            })
        })
        .optional()?)
}

fn shelf_kind(shelf: HomeShelf) -> String {
    format!("{SHELF_PREFIX}{}", shelf.name())
}

fn dated_albums(connection: &Connection, list: &ListRow) -> Result<Dated<Vec<Album>>, CacheError> {
    Ok(Dated {
        day: list.edition.parse().map_err(|_| InvalidRow::Date)?,
        value: albums::select(connection, list.id)?,
    })
}
