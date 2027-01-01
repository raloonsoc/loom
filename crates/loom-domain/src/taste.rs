mod mixes;
mod scores;
mod spread;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, SystemTime};

use jiff::civil::Date;

use crate::library::{Track, TrackOrigin};
use crate::listening::Listen;

const LIKING_HALF_LIFE_DAYS: f64 = 45.0;
const REPEAT_HALF_LIFE_DAYS: f64 = 8.0;
const REPEAT_WINDOW: Duration = Duration::from_hours(30 * 24);
const REPEAT_FEWEST_PLAYS: u32 = 2;
const REPEAT_FEWEST_SONGS: usize = 5;
const REPEAT_MOST_SONGS: usize = 30;
const HEARD_AT_ALL: Duration = Duration::from_secs(5);
const YEAR_PLACE: u64 = 10_000;
const MONTH_PLACE: u64 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DailySeed(u64);

impl From<Date> for DailySeed {
    fn from(date: Date) -> Self {
        let year = u64::from(date.year().unsigned_abs());
        let month = u64::from(date.month().unsigned_abs());
        let day = u64::from(date.day().unsigned_abs());
        Self(year * YEAR_PLACE + month * MONTH_PLACE + day)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyMix {
    pub artist: String,
    pub featuring: Vec<String>,
    pub tracks: Vec<Track>,
}

struct Song<'a> {
    track: &'a Track,
    artists: Vec<usize>,
    liking: f64,
    last_heard: Option<SystemTime>,
}

struct Artist {
    name: String,
    liking: f64,
    ties: BTreeMap<usize, f64>,
}

pub struct Taste<'a> {
    songs: Vec<Song<'a>>,
    artists: Vec<Artist>,
    history: Vec<&'a Listen>,
    now: SystemTime,
}

fn artist_key(name: &str) -> String {
    name.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn credited(track: &Track) -> impl Iterator<Item = &str> {
    let display = track
        .artists
        .artists
        .is_empty()
        .then_some(track.artists.display.as_deref())
        .flatten();
    track
        .artists
        .artists
        .iter()
        .map(|artist| artist.name.as_str())
        .chain(display)
}

impl<'a> Taste<'a> {
    #[must_use]
    pub fn new(
        tracks: impl IntoIterator<Item = &'a Track>,
        history: &'a [Listen],
        now: SystemTime,
    ) -> Self {
        let mut tracks: Vec<&Track> = tracks
            .into_iter()
            .filter(|track| track.origin == TrackOrigin::Library)
            .collect();
        tracks.sort_by(|first, second| first.id.cmp(&second.id));
        tracks.dedup_by(|second, first| first.id == second.id);
        let mut history: Vec<&Listen> = history.iter().collect();
        history.sort_by(|first, second| {
            (first.started_at, &first.track).cmp(&(second.started_at, &second.track))
        });

        let mut names = BTreeMap::new();
        for name in tracks.iter().flat_map(|track| credited(track)) {
            let key = artist_key(name);
            if !key.is_empty() {
                names.entry(key).or_insert_with(|| name.to_owned());
            }
        }
        let indices: BTreeMap<&String, usize> = names.keys().zip(0..).collect();
        let songs = tracks
            .into_iter()
            .map(|track| {
                let mut seen = BTreeSet::new();
                Song {
                    track,
                    artists: credited(track)
                        .filter_map(|name| indices.get(&artist_key(name)).copied())
                        .filter(|index| seen.insert(*index))
                        .collect(),
                    liking: 0.0,
                    last_heard: None,
                }
            })
            .collect();
        let artists = names
            .into_values()
            .map(|name| Artist {
                name,
                liking: 0.0,
                ties: BTreeMap::new(),
            })
            .collect();

        let mut taste = Self {
            songs,
            artists,
            history,
            now,
        };
        scores::learn(&mut taste);
        taste
    }

    #[must_use]
    pub fn mixes(&self, seed: DailySeed) -> Vec<DailyMix> {
        mixes::build(self, seed.0)
    }

    #[must_use]
    pub fn on_repeat(&self) -> Vec<Track> {
        let mut played: BTreeMap<usize, (f64, u32)> = BTreeMap::new();
        for listen in &self.history {
            let age = self.now.duration_since(listen.started_at);
            if age.is_ok_and(|age| age >= REPEAT_WINDOW) {
                continue;
            }
            let Some(index) = self.song_index(listen) else {
                continue;
            };
            let value = scores::value(listen, self.songs[index].track.duration);
            let (score, plays) = played.entry(index).or_default();
            *score += value * scores::fade(self.now, listen.started_at, REPEAT_HALF_LIFE_DAYS);
            *plays += u32::from(value > 0.0);
        }
        let mut repeated: Vec<(usize, f64)> = played
            .into_iter()
            .filter(|(_, (score, plays))| *score > 0.0 && *plays >= REPEAT_FEWEST_PLAYS)
            .map(|(index, (score, _))| (index, score))
            .collect();
        if repeated.len() < REPEAT_FEWEST_SONGS {
            return Vec::new();
        }
        repeated.sort_by(|first, second| second.1.total_cmp(&first.1));
        repeated
            .into_iter()
            .take(REPEAT_MOST_SONGS)
            .map(|(index, _)| self.songs[index].track.clone())
            .collect()
    }

    fn song_index(&self, listen: &Listen) -> Option<usize> {
        self.songs
            .binary_search_by(|song| song.track.id.cmp(&listen.track))
            .ok()
    }
}
