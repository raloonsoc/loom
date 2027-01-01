use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{
    AlbumId, ArtistCredits, BitDepth, Bitrate, ChannelCount, Contributor, ContributorRole,
    CreditedArtist, Decibels, Favorite, Hertz, InvalidLoudness, Peak, Rating, ReplayGain, ServerId,
    Track, TrackFormat, TrackId, TrackOrigin,
};
use rusqlite::{Connection, Row, params};

use super::albums::{
    cover_art, credited_artist, favorite, from_milliseconds, joined_credits, milliseconds,
};
use super::texts::{join_records, split_pairs, split_records};
use crate::error::{CacheError, InvalidRow};

const SELECT_SERVER: &str = "SELECT server_id FROM lists WHERE id = ?1";
const SAVE: &str = "INSERT INTO songs (server_id, id, title, album, album_id, artist_display, artists, \
     album_artist_display, album_artists, contributors, track_number, disc_number, year, \
     genre, duration_ms, cover_art, favorite, rating, track_gain, album_gain, track_peak, \
     album_peak, suffix, bit_rate, bit_depth, sample_rate, channels, last_played, podcast) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, \
     ?19, ?20, ?21, ?22, ?23, ?24, ?25, ?26, ?27, ?28, ?29) ON CONFLICT (server_id, id) DO \
     UPDATE SET title = excluded.title, album = excluded.album, album_id = excluded.album_id, \
     artist_display = excluded.artist_display, artists = excluded.artists, \
     album_artist_display = excluded.album_artist_display, album_artists = \
     excluded.album_artists, contributors = excluded.contributors, track_number = \
     excluded.track_number, disc_number = excluded.disc_number, year = excluded.year, genre = \
     excluded.genre, duration_ms = excluded.duration_ms, cover_art = excluded.cover_art, \
     favorite = excluded.favorite, rating = excluded.rating, track_gain = \
     excluded.track_gain, album_gain = excluded.album_gain, track_peak = excluded.track_peak, \
     album_peak = excluded.album_peak, suffix = excluded.suffix, bit_rate = \
     excluded.bit_rate, bit_depth = excluded.bit_depth, sample_rate = excluded.sample_rate, \
     channels = excluded.channels, last_played = excluded.last_played, podcast = \
     excluded.podcast RETURNING key";
const INSERT_ENTRY: &str = "INSERT INTO entries (list_id, position, song) VALUES (?1, ?2, ?3)";
const SELECT: &str = "SELECT key, id, title, album, album_id, artist_display, artists, album_artist_display, \
     album_artists, contributors, track_number, disc_number, year, genre, duration_ms, \
     cover_art, favorite, rating, track_gain, album_gain, track_peak, album_peak, suffix, \
     bit_rate, bit_depth, sample_rate, channels, last_played, podcast FROM songs WHERE \
     server_id = ?1";
const SELECT_ENTRIES: &str = "SELECT song FROM entries WHERE list_id = ?1 ORDER BY position";
const DELETE_UNUSED: &str = "DELETE FROM songs WHERE server_id = ?1 \
     AND NOT EXISTS (SELECT 1 FROM entries WHERE entries.song = songs.key)";

pub(super) type SongsByKey = HashMap<i64, Arc<Track>>;

pub(super) fn insert(
    connection: &Connection,
    list: i64,
    tracks: &[Arc<Track>],
) -> Result<(), CacheError> {
    let server: String = connection
        .prepare_cached(SELECT_SERVER)?
        .query_row([list], |row| row.get(0))?;
    let mut entry = connection.prepare_cached(INSERT_ENTRY)?;
    for (position, track) in (0_i64..).zip(tracks) {
        let song = save(connection, &server, track)?;
        entry.execute([list, position, song])?;
    }
    Ok(())
}

pub(super) fn select(connection: &Connection, server: &ServerId) -> Result<SongsByKey, CacheError> {
    let mut statement = connection.prepare_cached(SELECT)?;
    let mut rows = statement.query([server.as_ref()])?;
    let mut songs = SongsByKey::new();
    while let Some(row) = rows.next()? {
        songs.insert(row.get(0)?, Arc::new(song(row)?));
    }
    Ok(songs)
}

pub(super) fn entries(
    connection: &Connection,
    list: i64,
    songs: &SongsByKey,
) -> Result<Vec<Arc<Track>>, CacheError> {
    let mut statement = connection.prepare_cached(SELECT_ENTRIES)?;
    let mut rows = statement.query([list])?;
    let mut tracks = Vec::new();
    while let Some(row) = rows.next()? {
        tracks.extend(songs.get(&row.get(0)?).map(Arc::clone));
    }
    Ok(tracks)
}

pub(super) fn delete_unused(connection: &Connection, server: &str) -> Result<(), CacheError> {
    connection.execute(DELETE_UNUSED, [server])?;
    Ok(())
}

fn save(connection: &Connection, server: &str, track: &Track) -> Result<i64, CacheError> {
    let gain = &track.replay_gain;
    let format = &track.format;
    let key = connection.prepare_cached(SAVE)?.query_row(
        params![
            server,
            track.id.as_ref(),
            track.title,
            track.album,
            track.album_id.as_ref().map(AsRef::<str>::as_ref),
            track.artists.display,
            joined_credits(&track.artists),
            track.album_artists.display,
            joined_credits(&track.album_artists),
            joined_contributors(&track.contributors),
            track.track_number,
            track.disc_number,
            track.year,
            track.genre,
            track.duration.map(milliseconds).transpose()?,
            track.cover_art.as_ref().map(AsRef::<str>::as_ref),
            track.favorite == Favorite::Starred,
            u8::from(track.rating),
            gain.track_gain.map(Decibels::value),
            gain.album_gain.map(Decibels::value),
            gain.track_peak.map(Peak::amplitude),
            gain.album_peak.map(Peak::amplitude),
            format.suffix,
            format.bit_rate.map(Bitrate::kbps),
            format.bit_depth.map(BitDepth::bits),
            format.sample_rate.map(Hertz::value),
            format.channels.map(ChannelCount::count),
            track.last_played.map(|played| played.to_string()),
            track.origin == TrackOrigin::Podcast,
        ],
        |row| row.get(0),
    )?;
    Ok(key)
}

fn song(row: &Row<'_>) -> Result<Track, CacheError> {
    let texts = |index: usize| row.get::<_, Option<String>>(index);
    let credits = |display: usize| -> Result<ArtistCredits, CacheError> {
        Ok(ArtistCredits {
            display: texts(display)?,
            artists: split_pairs(texts(display + 1)?.as_deref(), credited_artist)?,
        })
    };
    Ok(Track {
        id: TrackId::try_from(row.get::<_, String>(1)?).map_err(InvalidRow::from)?,
        title: row.get(2)?,
        album: row.get(3)?,
        album_id: texts(4)?
            .map(AlbumId::try_from)
            .transpose()
            .map_err(InvalidRow::from)?,
        artists: credits(5)?,
        album_artists: credits(7)?,
        contributors: split_records(texts(9)?.as_deref(), contributor)?,
        track_number: row.get(10)?,
        disc_number: row.get(11)?,
        year: row.get(12)?,
        genre: row.get(13)?,
        duration: row
            .get::<_, Option<i64>>(14)?
            .map(from_milliseconds)
            .transpose()?,
        cover_art: cover_art(row.get(15)?)?,
        favorite: favorite(row.get(16)?),
        rating: Rating::try_from(row.get::<_, u8>(17)?).map_err(InvalidRow::from)?,
        replay_gain: replay_gain(row)?,
        format: format(row)?,
        last_played: texts(27)?
            .map(|played| played.parse().map_err(|_| InvalidRow::Date))
            .transpose()?,
        origin: if row.get(28)? {
            TrackOrigin::Podcast
        } else {
            TrackOrigin::Library
        },
    })
}

fn replay_gain(row: &Row<'_>) -> Result<ReplayGain, CacheError> {
    let gain = |index: usize| loudness(row, index, Decibels::try_from);
    let peak = |index: usize| loudness(row, index, Peak::try_from);
    Ok(ReplayGain {
        track_gain: gain(18)?,
        album_gain: gain(19)?,
        track_peak: peak(20)?,
        album_peak: peak(21)?,
    })
}

fn loudness<T>(
    row: &Row<'_>,
    index: usize,
    read: fn(f32) -> Result<T, InvalidLoudness>,
) -> Result<Option<T>, CacheError> {
    Ok(row
        .get::<_, Option<f32>>(index)?
        .map(read)
        .transpose()
        .map_err(InvalidRow::from)?)
}

fn format(row: &Row<'_>) -> Result<TrackFormat, CacheError> {
    Ok(TrackFormat {
        suffix: row.get(22)?,
        bit_rate: row
            .get::<_, Option<u32>>(23)?
            .map(Bitrate::try_from)
            .transpose()
            .map_err(InvalidRow::from)?,
        bit_depth: row
            .get::<_, Option<u8>>(24)?
            .map(BitDepth::try_from)
            .transpose()
            .map_err(InvalidRow::from)?,
        sample_rate: row
            .get::<_, Option<u32>>(25)?
            .map(Hertz::try_from)
            .transpose()
            .map_err(InvalidRow::from)?,
        channels: row
            .get::<_, Option<u8>>(26)?
            .map(ChannelCount::try_from)
            .transpose()
            .map_err(InvalidRow::from)?,
    })
}

fn joined_contributors(contributors: &[Contributor]) -> Option<String> {
    join_records(contributors.iter().map(|contributor| {
        [
            contributor.role.as_ref(),
            contributor.sub_role.as_deref().unwrap_or_default(),
            contributor.artist.id.as_ref().map_or("", AsRef::as_ref),
            contributor.artist.name.as_str(),
        ]
    }))
}

fn contributor(fields: &[&str]) -> Result<Contributor, InvalidRow> {
    let &[role, sub_role, id, name] = fields else {
        return Err(InvalidRow::Credit);
    };
    let artist: CreditedArtist = credited_artist(id, name)?;
    Ok(Contributor {
        role: ContributorRole::from(role),
        sub_role: (!sub_role.is_empty()).then(|| sub_role.to_owned()),
        artist,
    })
}
