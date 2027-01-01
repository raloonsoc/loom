use std::time::Duration;

use loom_domain::{
    Album, AlbumId, AlbumMetadata, ArtistCredits, ArtistId, CoverArtId, CreditedArtist, DiscTitle,
    ExplicitStatus, Favorite, Rating, ReleaseDate, ReleaseType,
};
use rusqlite::{Connection, Row, params};

use super::texts::{join, join_pairs, split, split_pairs};
use crate::error::{CacheError, InvalidRow};

const INSERT: &str = "INSERT INTO albums (list_id, position, id, name, artist_display, artists, \
     year, genres, track_count, duration_ms, cover_art, rating, favorite, last_played, sort_name, \
     disc_titles, release_types, release_year, release_month, release_day, record_labels, moods, \
     explicit_status) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, \
     ?16, ?17, ?18, ?19, ?20, ?21, ?22, ?23)";
const SELECT: &str = "SELECT id, name, artist_display, artists, year, genres, track_count, \
     duration_ms, cover_art, rating, favorite, last_played, sort_name, disc_titles, release_types, \
     release_year, release_month, release_day, record_labels, moods, explicit_status \
     FROM albums WHERE list_id = ?1 ORDER BY position";

pub(super) fn insert(
    connection: &Connection,
    list: i64,
    albums: &[Album],
) -> Result<(), CacheError> {
    let mut statement = connection.prepare_cached(INSERT)?;
    for (position, album) in (0_i64..).zip(albums) {
        let metadata = &album.metadata;
        let released = metadata.original_release_date;
        statement.execute(params![
            list,
            position,
            album.id.as_ref(),
            album.name,
            album.artists.display,
            joined_credits(&album.artists),
            album.year,
            join(album.genres.iter().map(String::as_str)),
            album.track_count,
            album.duration.map(milliseconds).transpose()?,
            album.cover_art.as_ref().map(AsRef::<str>::as_ref),
            u8::from(album.rating),
            album.favorite == Favorite::Starred,
            album.last_played.map(|played| played.to_string()),
            metadata.sort_name,
            join_pairs(
                metadata
                    .disc_titles
                    .iter()
                    .map(|disc| (disc.disc.to_string(), disc.title.as_str()))
            ),
            join(metadata.release_types.iter().map(AsRef::as_ref)),
            released.map(ReleaseDate::year),
            released.and_then(ReleaseDate::month),
            released.and_then(ReleaseDate::day),
            join(metadata.record_labels.iter().map(String::as_str)),
            join(metadata.moods.iter().map(String::as_str)),
            metadata.explicit_status.as_ref(),
        ])?;
    }
    Ok(())
}

pub(super) fn select(connection: &Connection, list: i64) -> Result<Vec<Album>, CacheError> {
    let mut statement = connection.prepare_cached(SELECT)?;
    let mut rows = statement.query([list])?;
    let mut albums = Vec::new();
    while let Some(row) = rows.next()? {
        albums.push(album(row)?);
    }
    Ok(albums)
}

fn album(row: &Row<'_>) -> Result<Album, CacheError> {
    let texts = |index: usize| row.get::<_, Option<String>>(index);
    let owned = |joined: Option<String>| split(joined.as_deref(), str::to_owned);
    Ok(Album {
        id: AlbumId::try_from(row.get::<_, String>(0)?).map_err(InvalidRow::from)?,
        name: row.get(1)?,
        artists: ArtistCredits {
            display: row.get(2)?,
            artists: split_pairs(texts(3)?.as_deref(), credited_artist)?,
        },
        year: row.get(4)?,
        genres: owned(texts(5)?),
        track_count: row.get(6)?,
        duration: row
            .get::<_, Option<i64>>(7)?
            .map(from_milliseconds)
            .transpose()?,
        cover_art: cover_art(row.get(8)?)?,
        rating: Rating::try_from(row.get::<_, u8>(9)?).map_err(InvalidRow::from)?,
        favorite: favorite(row.get(10)?),
        last_played: texts(11)?
            .map(|played| played.parse().map_err(|_| InvalidRow::Date))
            .transpose()?,
        metadata: AlbumMetadata {
            sort_name: row.get(12)?,
            disc_titles: split_pairs(texts(13)?.as_deref(), disc_title)?,
            release_types: split(texts(14)?.as_deref(), |text| ReleaseType::from(text)),
            original_release_date: release_date(row)?,
            record_labels: owned(texts(18)?),
            moods: owned(texts(19)?),
            explicit_status: ExplicitStatus::from(row.get::<_, String>(20)?.as_str()),
        },
    })
}

pub(super) fn joined_credits(credits: &ArtistCredits) -> Option<String> {
    join_pairs(credits.artists.iter().map(|artist| {
        let id = artist.id.as_ref().map(ToString::to_string);
        (id.unwrap_or_default(), artist.name.as_str())
    }))
}

pub(super) fn credited_artist(id: &str, name: &str) -> Result<CreditedArtist, InvalidRow> {
    Ok(CreditedArtist {
        id: (!id.is_empty())
            .then(|| ArtistId::try_from(id))
            .transpose()?,
        name: name.to_owned(),
    })
}

fn disc_title(disc: &str, title: &str) -> Result<DiscTitle, InvalidRow> {
    Ok(DiscTitle {
        disc: disc.parse().map_err(|_| InvalidRow::Number)?,
        title: title.to_owned(),
    })
}

fn release_date(row: &Row<'_>) -> Result<Option<ReleaseDate>, CacheError> {
    let Some(year) = row.get(15)? else {
        return Ok(None);
    };
    Ok(Some(
        ReleaseDate::new(year, row.get(16)?, row.get(17)?).map_err(InvalidRow::from)?,
    ))
}

pub(super) fn cover_art(id: Option<String>) -> Result<Option<CoverArtId>, InvalidRow> {
    Ok(id.map(CoverArtId::try_from).transpose()?)
}

pub(super) fn favorite(starred: bool) -> Favorite {
    if starred {
        Favorite::Starred
    } else {
        Favorite::Unstarred
    }
}

pub(super) fn milliseconds(duration: Duration) -> Result<i64, InvalidRow> {
    Ok(i64::try_from(duration.as_millis())?)
}

pub(super) fn from_milliseconds(milliseconds: i64) -> Result<Duration, InvalidRow> {
    Ok(Duration::from_millis(u64::try_from(milliseconds)?))
}
