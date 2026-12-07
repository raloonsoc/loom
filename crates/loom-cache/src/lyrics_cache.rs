use std::collections::HashMap;
use std::time::Duration;

use loom_domain::{
    AlbumId, ArtistCredits, CoverArtId, Favorite, Lyrics, Rating, ReplayGain, SearchQuery,
    ServerId, Track, TrackFormat, TrackId, TrackOrigin,
};
use rusqlite::OptionalExtension;

use crate::database::Database;
use crate::error::{CacheError, InvalidRow};

const REPLACE_TRACK: &str = "INSERT OR REPLACE INTO cached_lyrics \
     (server_id, track_id, title, artist, album, album_id, cover_art, duration_ms) \
     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
const DELETE_LINES: &str = "DELETE FROM cached_lyric_lines WHERE server_id = ?1 AND track_id = ?2";
const INSERT_LINE: &str = "INSERT INTO cached_lyric_lines \
     (text, server_id, track_id, line, start_ms) VALUES (?1, ?2, ?3, ?4, ?5)";
const MATCH_LINES: &str = "SELECT track_id, line, start_ms FROM cached_lyric_lines \
     WHERE cached_lyric_lines MATCH ?1 AND server_id = ?2 ORDER BY rank";
const SELECT_TRACK: &str = "SELECT title, artist, album, album_id, cover_art, duration_ms \
     FROM cached_lyrics WHERE server_id = ?1 AND track_id = ?2";
const PREFIX_MARK: char = '*';
const QUOTE: char = '"';
const ESCAPED_QUOTE: &str = "\"\"";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LyricsMatch {
    pub track: Track,
    pub lines: usize,
    pub first: Option<Duration>,
}

struct LineHit {
    track: String,
    line: i64,
    start_ms: Option<i64>,
}

struct TrackRow {
    title: String,
    artist: Option<String>,
    album: Option<String>,
    album_id: Option<String>,
    cover_art: Option<String>,
    duration_ms: Option<i64>,
}

fn lyric_lines(lyrics: &Lyrics) -> Vec<(String, Option<Duration>)> {
    match lyrics {
        Lyrics::Synced(synced) => synced
            .lines()
            .iter()
            .map(|line| (line.text.clone(), Some(line.start)))
            .collect(),
        Lyrics::Plain(text) => text.lines().map(|line| (line.to_owned(), None)).collect(),
    }
}

fn match_expression(query: &SearchQuery) -> String {
    let words = query.as_ref().split_whitespace().collect::<Vec<_>>();
    let last = words.len().saturating_sub(1);
    words
        .iter()
        .enumerate()
        .map(|(position, word)| {
            let quoted = format!("{QUOTE}{}{QUOTE}", word.replace(QUOTE, ESCAPED_QUOTE));
            if position == last {
                format!("{quoted}{PREFIX_MARK}")
            } else {
                quoted
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn milliseconds(duration: Duration) -> Result<i64, InvalidRow> {
    Ok(i64::try_from(duration.as_millis())?)
}

fn duration(milliseconds: i64) -> Result<Duration, InvalidRow> {
    Ok(Duration::from_millis(u64::try_from(milliseconds)?))
}

impl TrackRow {
    fn into_track(self, id: TrackId) -> Result<Track, InvalidRow> {
        Ok(Track {
            id,
            title: self.title,
            album: self.album,
            album_id: self.album_id.map(AlbumId::try_from).transpose()?,
            artists: ArtistCredits::new(self.artist, Vec::new()),
            album_artists: ArtistCredits::default(),
            contributors: Vec::new(),
            track_number: None,
            disc_number: None,
            year: None,
            genre: None,
            duration: self.duration_ms.map(duration).transpose()?,
            cover_art: self.cover_art.map(CoverArtId::try_from).transpose()?,
            favorite: Favorite::Unstarred,
            rating: Rating::Unrated,
            replay_gain: ReplayGain::default(),
            format: TrackFormat::default(),
            last_played: None,
            origin: TrackOrigin::Library,
        })
    }
}

impl Database {
    /// # Errors
    ///
    /// Returns [`CacheError`] when the lyrics cannot be stored.
    #[tracing::instrument(skip_all, fields(server_id = %server, track = %track.id))]
    pub fn keep_lyrics(
        &self,
        server: &ServerId,
        track: &Track,
        lyrics: &Lyrics,
    ) -> Result<(), CacheError> {
        let duration_ms = track.duration.map(milliseconds).transpose()?;
        let transaction = self.connection.unchecked_transaction()?;
        transaction.execute(
            REPLACE_TRACK,
            rusqlite::params![
                server.as_ref(),
                track.id.as_ref(),
                track.title,
                track.artists.display,
                track.album,
                track.album_id.as_ref().map(AsRef::<str>::as_ref),
                track.cover_art.as_ref().map(AsRef::<str>::as_ref),
                duration_ms,
            ],
        )?;
        transaction.execute(DELETE_LINES, [server.as_ref(), track.id.as_ref()])?;
        for (line, (text, start)) in (0_i64..).zip(lyric_lines(lyrics)) {
            let start_ms = start.map(milliseconds).transpose()?;
            transaction.execute(
                INSERT_LINE,
                rusqlite::params![text, server.as_ref(), track.id.as_ref(), line, start_ms],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// # Errors
    ///
    /// Returns [`CacheError`] when the lyrics cannot be searched or a stored
    /// row is invalid.
    #[tracing::instrument(skip_all, fields(server_id = %server))]
    pub fn search_lyrics(
        &self,
        server: &ServerId,
        query: &SearchQuery,
        limit: usize,
    ) -> Result<Vec<LyricsMatch>, CacheError> {
        let mut statement = self.connection.prepare_cached(MATCH_LINES)?;
        let hits = statement
            .query_map(
                rusqlite::params![match_expression(query), server.as_ref()],
                |row| {
                    Ok(LineHit {
                        track: row.get(0)?,
                        line: row.get(1)?,
                        start_ms: row.get(2)?,
                    })
                },
            )?
            .collect::<Result<Vec<_>, _>>()?;
        let mut order = Vec::new();
        let mut grouped: HashMap<String, Vec<LineHit>> = HashMap::new();
        for hit in hits {
            if !grouped.contains_key(&hit.track) {
                order.push(hit.track.clone());
            }
            grouped.entry(hit.track.clone()).or_default().push(hit);
        }
        order
            .into_iter()
            .take(limit)
            .filter_map(|track| Some((grouped.remove(&track)?, track)))
            .map(|(hits, track)| self.lyrics_match(server, &track, &hits))
            .filter_map(Result::transpose)
            .collect()
    }

    fn lyrics_match(
        &self,
        server: &ServerId,
        track: &str,
        hits: &[LineHit],
    ) -> Result<Option<LyricsMatch>, CacheError> {
        let row = self
            .connection
            .query_row(SELECT_TRACK, [server.as_ref(), track], |row| {
                Ok(TrackRow {
                    title: row.get(0)?,
                    artist: row.get(1)?,
                    album: row.get(2)?,
                    album_id: row.get(3)?,
                    cover_art: row.get(4)?,
                    duration_ms: row.get(5)?,
                })
            })
            .optional()?;
        let Some(row) = row else {
            return Ok(None);
        };
        let first = hits
            .iter()
            .min_by_key(|hit| hit.line)
            .and_then(|hit| hit.start_ms)
            .map(duration)
            .transpose()?;
        let track = row.into_track(TrackId::try_from(track).map_err(InvalidRow::from)?)?;
        Ok(Some(LyricsMatch {
            track,
            lines: hits.len(),
            first,
        }))
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::time::Duration;

    use loom_domain::{
        CredentialKind, LyricLine, Lyrics, LyricsOffset, SearchQuery, Server, ServerUrl,
        SyncedLyrics, Track,
    };

    use super::*;

    const URL: &str = "https://music.example.com";
    const USERNAME: &str = "alice";
    const THIRD_LINE_START: Duration = Duration::from_millis(12_500);
    const LINES: [(&str, u64); 4] = [
        ("I've looked at clouds from both sides now", 0),
        ("From up and down and still somehow", 5_000),
        ("It's cloud illusions I recall", 12_500),
        ("I really don't know clouds at all", 18_000),
    ];

    fn server(database: &Database) -> Result<Server, Box<dyn Error>> {
        Ok(database.add_server(
            &ServerUrl::try_from(URL)?,
            USERNAME,
            CredentialKind::Password,
        )?)
    }

    fn track(id: &str) -> Result<Track, Box<dyn Error>> {
        Ok(TrackRow {
            title: format!("Song {id}"),
            artist: Some("Joni Mitchell".to_owned()),
            album: Some("Clouds".to_owned()),
            album_id: Some("album-clouds".to_owned()),
            cover_art: None,
            duration_ms: Some(220_000),
        }
        .into_track(TrackId::try_from(id)?)?)
    }

    fn synced() -> Lyrics {
        Lyrics::Synced(SyncedLyrics::new(
            LINES
                .iter()
                .map(|(text, start)| LyricLine {
                    start: Duration::from_millis(*start),
                    text: (*text).to_owned(),
                })
                .collect(),
            LyricsOffset::default(),
        ))
    }

    fn search(
        database: &Database,
        server: &Server,
        text: &str,
    ) -> Result<Vec<LyricsMatch>, Box<dyn Error>> {
        Ok(database.search_lyrics(&server.id, &SearchQuery::try_from(text)?, 10)?)
    }

    #[test]
    fn finds_a_word_from_the_third_line_with_its_time() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        let song = track("both-sides")?;
        database.keep_lyrics(&server.id, &song, &synced())?;

        let found = search(&database, &server, "illusions")?;

        assert_eq!(
            found,
            vec![LyricsMatch {
                track: song,
                lines: 1,
                first: Some(THIRD_LINE_START),
            }]
        );
        Ok(())
    }

    #[test]
    fn counts_every_matching_line_and_matches_word_prefixes() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        database.keep_lyrics(&server.id, &track("both-sides")?, &synced())?;

        let found = search(&database, &server, "cloud")?;

        assert_eq!(
            found
                .iter()
                .map(|found| (found.lines, found.first))
                .collect::<Vec<_>>(),
            vec![(3, Some(Duration::ZERO))]
        );
        Ok(())
    }

    #[test]
    fn a_word_in_no_lyrics_finds_nothing() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        database.keep_lyrics(&server.id, &track("both-sides")?, &synced())?;

        assert_eq!(search(&database, &server, "tambourine")?, Vec::new());
        assert_eq!(search(&database, &server, "\"quoted\" OR")?, Vec::new());
        Ok(())
    }

    #[test]
    fn keeping_lyrics_again_replaces_the_old_lines() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        let song = track("both-sides")?;
        database.keep_lyrics(&server.id, &song, &synced())?;

        database.keep_lyrics(
            &server.id,
            &song,
            &Lyrics::Plain("Rows and floes".to_owned()),
        )?;

        assert_eq!(search(&database, &server, "illusions")?, Vec::new());
        assert_eq!(
            search(&database, &server, "floes")?
                .iter()
                .map(|found| (found.lines, found.first))
                .collect::<Vec<_>>(),
            vec![(1, None)]
        );
        Ok(())
    }

    #[test]
    fn forgetting_the_server_drops_its_lyrics() -> Result<(), Box<dyn Error>> {
        let database = Database::open_in_memory()?;
        let server = server(&database)?;
        database.keep_lyrics(&server.id, &track("both-sides")?, &synced())?;

        database.remove_server(&server.id)?;
        let other = self::server(&database)?;

        assert_eq!(search(&database, &other, "illusions")?, Vec::new());
        let orphans: i64 = database.connection.query_row(
            "SELECT count(*) FROM cached_lyric_lines",
            [],
            |row| row.get(0),
        )?;
        assert_eq!(orphans, 0);
        Ok(())
    }
}
