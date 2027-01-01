use loom_domain::{Playlist, PlaylistId, PlaylistVisibility};
use rusqlite::{Connection, params};

use super::albums::{cover_art, from_milliseconds, milliseconds};
use crate::error::{CacheError, InvalidRow};

const INSERT: &str = "INSERT INTO playlists \
     (list_id, position, id, name, owner, comment, track_count, duration_ms, cover_art, public) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const SELECT: &str = "SELECT id, name, owner, comment, track_count, duration_ms, cover_art, \
     public FROM playlists WHERE list_id = ?1 ORDER BY position";

pub(super) fn insert(
    connection: &Connection,
    list: i64,
    playlists: &[Playlist],
) -> Result<(), CacheError> {
    let mut statement = connection.prepare_cached(INSERT)?;
    for (position, playlist) in (0_i64..).zip(playlists) {
        statement.execute(params![
            list,
            position,
            playlist.id.as_ref(),
            playlist.name,
            playlist.owner,
            playlist.comment,
            playlist.track_count,
            milliseconds(playlist.duration)?,
            playlist.cover_art.as_ref().map(AsRef::<str>::as_ref),
            playlist.visibility == PlaylistVisibility::Public,
        ])?;
    }
    Ok(())
}

pub(super) fn select(connection: &Connection, list: i64) -> Result<Vec<Playlist>, CacheError> {
    let mut statement = connection.prepare_cached(SELECT)?;
    let mut rows = statement.query([list])?;
    let mut playlists = Vec::new();
    while let Some(row) = rows.next()? {
        playlists.push(Playlist {
            id: PlaylistId::try_from(row.get::<_, String>(0)?).map_err(InvalidRow::from)?,
            name: row.get(1)?,
            owner: row.get(2)?,
            comment: row.get(3)?,
            track_count: row.get(4)?,
            duration: from_milliseconds(row.get(5)?)?,
            cover_art: cover_art(row.get(6)?)?,
            visibility: if row.get(7)? {
                PlaylistVisibility::Public
            } else {
                PlaylistVisibility::Private
            },
        });
    }
    Ok(playlists)
}
