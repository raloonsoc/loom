use loom_domain::{Artist, ArtistId, Favorite};
use rusqlite::{Connection, params};

use super::albums::{cover_art, favorite};
use crate::error::{CacheError, InvalidRow};

const INSERT: &str = "INSERT INTO artists \
     (list_id, position, id, name, album_count, cover_art, favorite) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const SELECT: &str = "SELECT id, name, album_count, cover_art, favorite \
     FROM artists WHERE list_id = ?1 ORDER BY position";

pub(super) fn insert(
    connection: &Connection,
    list: i64,
    artists: &[Artist],
) -> Result<(), CacheError> {
    let mut statement = connection.prepare_cached(INSERT)?;
    for (position, artist) in (0_i64..).zip(artists) {
        statement.execute(params![
            list,
            position,
            artist.id.as_ref(),
            artist.name,
            artist.album_count,
            artist.cover_art.as_ref().map(AsRef::<str>::as_ref),
            artist.favorite == Favorite::Starred,
        ])?;
    }
    Ok(())
}

pub(super) fn select(connection: &Connection, list: i64) -> Result<Vec<Artist>, CacheError> {
    let mut statement = connection.prepare_cached(SELECT)?;
    let mut rows = statement.query([list])?;
    let mut artists = Vec::new();
    while let Some(row) = rows.next()? {
        artists.push(Artist {
            id: ArtistId::try_from(row.get::<_, String>(0)?).map_err(InvalidRow::from)?,
            name: row.get(1)?,
            album_count: row.get(2)?,
            cover_art: cover_art(row.get(3)?)?,
            favorite: favorite(row.get(4)?),
        });
    }
    Ok(artists)
}
