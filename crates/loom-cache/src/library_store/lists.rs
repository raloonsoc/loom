use std::fmt::{self, Display};

use loom_domain::{AlbumId, ArtistId, HomeShelf, PlaylistId, ServerId};
use rusqlite::{Connection, OptionalExtension, params};

use super::{LibraryScope, songs};
use crate::error::CacheError;

const EVERY_FOLDER: &str = "";
const NO_SUBJECT: &str = "";
const SHELF_PREFIX: &str = "shelf-";
const SELECT: &str = "SELECT id, edition, fingerprint FROM lists \
     WHERE server_id = ?1 AND music_folder = ?2 AND kind = ?3 AND subject = ?4";
const SELECT_SUBJECTS: &str = "SELECT id, subject FROM lists WHERE server_id = ?1 AND kind = ?2";
const DELETE: &str = "DELETE FROM lists WHERE id = ?1";
const INSERT: &str = "INSERT INTO lists \
     (server_id, music_folder, kind, subject, edition, fingerprint) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
const DELETE_MISSING_ALBUMS: &str = "DELETE FROM lists WHERE server_id = ?1 AND kind = ?2 \
     AND subject NOT IN (SELECT id FROM albums WHERE list_id = ?3)";
const DELETE_MISSING_PLAYLISTS: &str = "DELETE FROM lists WHERE server_id = ?1 AND kind = ?2 \
     AND subject NOT IN (SELECT id FROM playlists WHERE list_id = ?3)";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ListKind {
    Albums,
    Artists,
    Playlists,
    Features,
    Featured,
    Shelf(HomeShelf),
    Songs,
    Album,
    Artist,
    ArtistInfo,
    TopSongs,
    PlaylistSongs,
}

impl Display for ListKind {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Albums => "albums",
            Self::Artists => "artists",
            Self::Playlists => "playlists",
            Self::Features => "features",
            Self::Featured => "featured",
            Self::Shelf(row) => return write!(formatter, "{SHELF_PREFIX}{}", row.name()),
            Self::Songs => "songs",
            Self::Album => "album",
            Self::Artist => "artist",
            Self::ArtistInfo => "artist-info",
            Self::TopSongs => "top-songs",
            Self::PlaylistSongs => "playlist-songs",
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) struct ListKey<'a> {
    pub(super) server: &'a ServerId,
    folder: &'a str,
    kind: ListKind,
    subject: &'a str,
}

impl<'a> ListKey<'a> {
    pub(super) fn in_folder(scope: &'a LibraryScope, kind: ListKind) -> Self {
        Self {
            server: &scope.server,
            folder: scope.folder.as_ref().map_or(EVERY_FOLDER, AsRef::as_ref),
            kind,
            subject: NO_SUBJECT,
        }
    }

    pub(super) const fn on_server(server: &'a ServerId, kind: ListKind) -> Self {
        Self {
            server,
            folder: EVERY_FOLDER,
            kind,
            subject: NO_SUBJECT,
        }
    }

    pub(super) fn album(server: &'a ServerId, album: &'a AlbumId) -> Self {
        Self::about(server, ListKind::Album, album.as_ref())
    }

    pub(super) fn artist(server: &'a ServerId, kind: ListKind, artist: &'a ArtistId) -> Self {
        Self::about(server, kind, artist.as_ref())
    }

    pub(super) fn playlist(server: &'a ServerId, playlist: &'a PlaylistId) -> Self {
        Self::about(server, ListKind::PlaylistSongs, playlist.as_ref())
    }

    const fn about(server: &'a ServerId, kind: ListKind, subject: &'a str) -> Self {
        Self {
            server,
            folder: EVERY_FOLDER,
            kind,
            subject,
        }
    }
}

pub(super) struct ListRow {
    pub(super) id: i64,
    pub(super) edition: String,
    pub(super) fingerprint: Option<Vec<u8>>,
}

pub(super) fn find(
    connection: &Connection,
    key: &ListKey<'_>,
) -> Result<Option<ListRow>, CacheError> {
    Ok(connection
        .prepare_cached(SELECT)?
        .query_row(
            params![
                key.server.as_ref(),
                key.folder,
                key.kind.to_string(),
                key.subject
            ],
            |row| {
                Ok(ListRow {
                    id: row.get(0)?,
                    edition: row.get(1)?,
                    fingerprint: row.get(2)?,
                })
            },
        )
        .optional()?)
}

pub(super) fn subjects(
    connection: &Connection,
    server: &ServerId,
    kind: ListKind,
) -> Result<Vec<(i64, String)>, CacheError> {
    Ok(connection
        .prepare_cached(SELECT_SUBJECTS)?
        .query_map([server.as_ref(), &kind.to_string()], |row| {
            Ok((row.get(0)?, row.get(1)?))
        })?
        .collect::<Result<_, _>>()?)
}

pub(super) fn start_again(
    connection: &Connection,
    key: &ListKey<'_>,
    saved: Option<&ListRow>,
    edition: &str,
    fingerprint: &[u8],
) -> Result<i64, CacheError> {
    if let Some(list) = saved {
        connection.execute(DELETE, [list.id])?;
    }
    connection.execute(
        INSERT,
        params![
            key.server.as_ref(),
            key.folder,
            key.kind.to_string(),
            key.subject,
            edition,
            fingerprint,
        ],
    )?;
    Ok(connection.last_insert_rowid())
}

pub(super) fn tidy(
    connection: &Connection,
    key: &ListKey<'_>,
    list: i64,
) -> Result<(), CacheError> {
    let missing = match key.kind {
        ListKind::Albums if key.folder == EVERY_FOLDER => {
            Some((DELETE_MISSING_ALBUMS, ListKind::Album))
        }
        ListKind::Playlists => Some((DELETE_MISSING_PLAYLISTS, ListKind::PlaylistSongs)),
        ListKind::Songs => None,
        _ => return Ok(()),
    };
    if let Some((delete, kind)) = missing {
        connection.execute(delete, params![key.server.as_ref(), kind.to_string(), list])?;
    }
    songs::delete_unused(connection, key.server.as_ref())
}
