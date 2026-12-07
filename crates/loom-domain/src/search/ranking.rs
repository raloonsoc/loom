use std::cmp::Reverse;

use super::SearchQuery;
use crate::{Album, Artist, LibraryItems, Track};

const VERSION_OPENERS: [char; 2] = ['(', '['];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchField {
    Album,
    Artist,
    Version,
    Title,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Strength {
    Contains,
    Prefix,
    Exact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Weight {
    Credit,
    Version,
    Name,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Score {
    strength: Strength,
    weight: Weight,
    field: MatchField,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ranked<T> {
    pub item: T,
    pub matched: Option<MatchField>,
    score: Option<Score>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResultKind {
    Song,
    Album,
    Artist,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RankedResults {
    pub top: Option<ResultKind>,
    pub tracks: Vec<Ranked<Track>>,
    pub albums: Vec<Ranked<Album>>,
    pub artists: Vec<Ranked<Artist>>,
}

impl RankedResults {
    #[must_use]
    pub fn new(items: LibraryItems, query: &SearchQuery) -> Self {
        let needle = query.as_ref().to_lowercase();
        let tracks = rank(items.tracks, |track| track_score(track, &needle));
        let albums = rank(items.albums, |album| album_score(album, &needle));
        let artists = rank(items.artists, |artist| {
            name_score(&artist.name, &needle, MatchField::Artist)
        });
        let top = [
            (ResultKind::Song, best(&tracks)),
            (ResultKind::Album, best(&albums)),
            (ResultKind::Artist, best(&artists)),
        ]
        .into_iter()
        .filter_map(|(kind, score)| Some((kind, score?)))
        .rev()
        .max_by_key(|(_, score)| *score)
        .map(|(kind, _)| kind);
        Self {
            top,
            tracks,
            albums,
            artists,
        }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.tracks.is_empty() && self.albums.is_empty() && self.artists.is_empty()
    }
}

fn rank<T>(items: Vec<T>, score: impl Fn(&T) -> Option<Score>) -> Vec<Ranked<T>> {
    let mut ranked = items
        .into_iter()
        .map(|item| {
            let score = score(&item);
            Ranked {
                item,
                matched: score.map(|score| score.field),
                score,
            }
        })
        .collect::<Vec<_>>();
    ranked.sort_by_key(|ranked| Reverse(ranked.score));
    ranked
}

fn best<T>(ranked: &[Ranked<T>]) -> Option<Score> {
    ranked.first().and_then(|ranked| ranked.score)
}

fn strength(text: &str, needle: &str) -> Option<Strength> {
    if text == needle {
        Some(Strength::Exact)
    } else if text.starts_with(needle) {
        Some(Strength::Prefix)
    } else if text.contains(needle) {
        Some(Strength::Contains)
    } else {
        None
    }
}

fn title_score(title: &str, needle: &str) -> Option<Score> {
    let title = title.to_lowercase();
    let strength = strength(&title, needle)?;
    let base = title
        .find(VERSION_OPENERS)
        .map_or(title.as_str(), |opener| &title[..opener]);
    let (weight, field) = if base.contains(needle) || strength == Strength::Exact {
        (Weight::Name, MatchField::Title)
    } else {
        (Weight::Version, MatchField::Version)
    };
    Some(Score {
        strength,
        weight,
        field,
    })
}

fn name_score(name: &str, needle: &str, field: MatchField) -> Option<Score> {
    Some(Score {
        strength: strength(&name.to_lowercase(), needle)?,
        weight: Weight::Name,
        field,
    })
}

fn credit_score(credit: Option<&str>, needle: &str, field: MatchField) -> Option<Score> {
    Some(Score {
        strength: strength(&credit?.to_lowercase(), needle)?,
        weight: Weight::Credit,
        field,
    })
}

fn track_score(track: &Track, needle: &str) -> Option<Score> {
    [
        title_score(&track.title, needle),
        credit_score(track.artists.display.as_deref(), needle, MatchField::Artist),
        credit_score(track.album.as_deref(), needle, MatchField::Album),
    ]
    .into_iter()
    .flatten()
    .max()
}

fn album_score(album: &Album, needle: &str) -> Option<Score> {
    [
        title_score(&album.name, needle),
        credit_score(album.artists.display.as_deref(), needle, MatchField::Artist),
    ]
    .into_iter()
    .flatten()
    .max()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::queue::tests::track;
    use crate::{ArtistCredits, ArtistId, Favorite, IdError};

    const LEMONADE: &str = "LEMONADE";
    const LEMONADE_FEATURING: &str = "LEMONADE (feat. Becky G)";

    fn titled(id: &str, title: &str, artist: Option<&str>) -> Result<Track, IdError> {
        let mut track = track(id)?;
        track.title = title.to_owned();
        track.artists = ArtistCredits {
            display: artist.map(str::to_owned),
            artists: Vec::new(),
        };
        Ok(track)
    }

    fn artist(name: &str) -> Result<Artist, IdError> {
        Ok(Artist {
            id: ArtistId::try_from(name)?,
            name: name.to_owned(),
            album_count: None,
            cover_art: None,
            favorite: Favorite::Unstarred,
        })
    }

    fn query(text: &str) -> Result<SearchQuery, Box<dyn std::error::Error>> {
        Ok(SearchQuery::try_from(text)?)
    }

    fn titles(results: &RankedResults) -> Vec<&str> {
        results
            .tracks
            .iter()
            .map(|ranked| ranked.item.title.as_str())
            .collect()
    }

    #[test]
    fn an_exact_title_outranks_a_longer_title_that_contains_the_query()
    -> Result<(), Box<dyn std::error::Error>> {
        let items = LibraryItems {
            tracks: vec![
                titled("featuring", LEMONADE_FEATURING, None)?,
                titled("plain", LEMONADE, None)?,
            ],
            ..LibraryItems::default()
        };

        let results = RankedResults::new(items, &query("lemonade")?);

        assert_eq!(titles(&results), vec![LEMONADE, LEMONADE_FEATURING]);
        assert_eq!(results.top, Some(ResultKind::Song));
        Ok(())
    }

    #[test]
    fn a_title_match_outranks_an_artist_match() -> Result<(), Box<dyn std::error::Error>> {
        let items = LibraryItems {
            tracks: vec![
                titled("by-artist", "Coyote", Some("Lemon Jelly"))?,
                titled("titled", "Lemon Tree", Some("Fools Garden"))?,
            ],
            ..LibraryItems::default()
        };

        let results = RankedResults::new(items, &query("lemon")?);

        assert_eq!(titles(&results), vec!["Lemon Tree", "Coyote"]);
        let matched = results
            .tracks
            .iter()
            .map(|ranked| ranked.matched)
            .collect::<Vec<_>>();
        assert_eq!(
            matched,
            vec![Some(MatchField::Title), Some(MatchField::Artist)]
        );
        Ok(())
    }

    #[test]
    fn a_match_inside_the_parentheses_is_tagged_as_the_version()
    -> Result<(), Box<dyn std::error::Error>> {
        let items = LibraryItems {
            tracks: vec![titled("live", "Both Sides Now (Live)", None)?],
            ..LibraryItems::default()
        };

        let results = RankedResults::new(items, &query("live")?);

        assert_eq!(
            results.tracks.first().and_then(|ranked| ranked.matched),
            Some(MatchField::Version)
        );
        Ok(())
    }

    #[test]
    fn an_artist_named_exactly_like_the_query_is_the_top_result()
    -> Result<(), Box<dyn std::error::Error>> {
        let items = LibraryItems {
            artists: vec![artist("Joni Mitchell")?],
            tracks: vec![titled("river", "River", Some("Joni Mitchell"))?],
            ..LibraryItems::default()
        };

        let results = RankedResults::new(items, &query("joni mitchell")?);

        assert_eq!(results.top, Some(ResultKind::Artist));
        Ok(())
    }

    #[test]
    fn results_the_server_matched_on_other_fields_keep_their_order_and_no_top()
    -> Result<(), Box<dyn std::error::Error>> {
        let items = LibraryItems {
            tracks: vec![
                titled("first", "One", None)?,
                titled("second", "Two", None)?,
            ],
            ..LibraryItems::default()
        };

        let results = RankedResults::new(items, &query("lyric")?);

        assert_eq!(titles(&results), vec!["One", "Two"]);
        assert_eq!(results.top, None);
        Ok(())
    }
}
