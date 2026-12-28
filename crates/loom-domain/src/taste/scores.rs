use std::collections::BTreeMap;
use std::time::{Duration, SystemTime};

use super::{HEARD_AT_ALL, LIKING_HALF_LIFE_DAYS, Song, Taste};
use crate::library::Favorite;
use crate::listening::{Listen, ListenEnd};

const SECONDS_PER_DAY: f64 = 86_400.0;
const HALF: f64 = 0.5;
const MOSTLY: f64 = 0.85;
const UNKNOWN_PART: f64 = 0.5;
const FULL_VALUE: f64 = 1.0;
const HALF_VALUE: f64 = 0.5;
const STARRED_SONG_BONUS: f64 = 2.0;
const STARRED_ARTIST_BONUS: f64 = 1.0;
const LIBRARY_PRESENCE: f64 = 0.6;
const DISLIKED: f64 = -1.2;
const BASE_WEIGHT: f64 = 0.6;
const LIKING_WEIGHT: f64 = 0.5;
const LEAST_LIKING: f64 = -1.5;
const MOST_LIKING: f64 = 6.0;
const LEAST_WEIGHT: f64 = 0.05;
const MOST_ARTIST_LIKING: f64 = 30.0;
const ARTIST_SCALE: f64 = 10.0;
const JUST_HEARD_PENALTY: f64 = 0.7;
const JUST_HEARD_HALF_LIFE_DAYS: f64 = 1.5;
const TIE_PER_SHARED_SONG: f64 = 1.0;
const TIE_PER_SUCCESSION: f64 = 0.4;
const SUCCESSION_WINDOW: Duration = Duration::from_mins(30);

pub(super) fn count(value: usize) -> f64 {
    f64::from(u32::try_from(value).unwrap_or(u32::MAX))
}

pub(super) fn fade(now: SystemTime, at: SystemTime, half_life_days: f64) -> f64 {
    let age = now.duration_since(at).unwrap_or_default();
    HALF.powf(age.as_secs_f64() / SECONDS_PER_DAY / half_life_days)
}

pub(super) fn value(listen: &Listen, track_length: Option<Duration>) -> f64 {
    let part = listen
        .length
        .or(track_length)
        .filter(|length| !length.is_zero())
        .map_or(UNKNOWN_PART, |length| {
            (listen.heard.as_secs_f64() / length.as_secs_f64()).min(1.0)
        });
    let finished = listen.end == ListenEnd::Finished && part >= HALF;
    if part >= MOSTLY || finished {
        return FULL_VALUE;
    }
    if part >= HALF {
        return HALF_VALUE;
    }
    if listen.end == ListenEnd::Skipped {
        return part - 1.0;
    }
    0.0
}

pub(super) fn offered(song: &Song<'_>) -> bool {
    song.liking > DISLIKED
}

pub(super) fn weight(taste: &Taste<'_>, song: &Song<'_>) -> f64 {
    let liking = song.liking.clamp(LEAST_LIKING, MOST_LIKING);
    let artist = song
        .artists
        .iter()
        .map(|&index| taste.artists[index].liking)
        .fold(0.0, f64::max)
        .min(MOST_ARTIST_LIKING);
    let rest = song.last_heard.map_or(1.0, |heard| {
        1.0 - JUST_HEARD_PENALTY * fade(taste.now, heard, JUST_HEARD_HALF_LIFE_DAYS)
    });
    (BASE_WEIGHT + liking * LIKING_WEIGHT).max(LEAST_WEIGHT) * (1.0 + artist / ARTIST_SCALE) * rest
}

pub(super) fn learn(taste: &mut Taste<'_>) {
    learn_from_history(taste);
    learn_from_library(taste);
    learn_ties(taste);
}

fn learn_from_history(taste: &mut Taste<'_>) {
    for position in 0..taste.history.len() {
        let listen = taste.history[position];
        let Some(index) = taste.song_index(listen) else {
            continue;
        };
        let fade = fade(taste.now, listen.started_at, LIKING_HALF_LIFE_DAYS);
        let song = &mut taste.songs[index];
        if listen.heard >= HEARD_AT_ALL {
            song.last_heard = Some(listen.started_at);
        }
        let liked = value(listen, song.track.duration) * fade;
        song.liking += liked;
        let shared = liked / count(song.artists.len().max(1)).sqrt();
        for &artist in &song.artists {
            taste.artists[artist].liking += shared;
        }
    }
}

fn learn_from_library(taste: &mut Taste<'_>) {
    let mut kept: BTreeMap<usize, usize> = BTreeMap::new();
    for song in &mut taste.songs {
        let starred = song.track.favorite == Favorite::Starred;
        if starred {
            song.liking += STARRED_SONG_BONUS;
        }
        for &artist in &song.artists {
            *kept.entry(artist).or_default() += 1;
            if starred {
                taste.artists[artist].liking += STARRED_ARTIST_BONUS;
            }
        }
    }
    for (artist, songs) in kept {
        taste.artists[artist].liking += count(songs).ln_1p() * LIBRARY_PRESENCE;
    }
}

fn learn_ties(taste: &mut Taste<'_>) {
    let mut ties = Vec::new();
    for song in &taste.songs {
        for (position, &first) in song.artists.iter().enumerate() {
            for &second in &song.artists[position + 1..] {
                ties.push((first, second, TIE_PER_SHARED_SONG));
            }
        }
    }
    let liked: Vec<(&Listen, usize)> = taste
        .history
        .iter()
        .filter_map(|&listen| {
            let song = &taste.songs[taste.song_index(listen)?];
            let artist = *song.artists.first()?;
            (value(listen, song.track.duration) > 0.0).then_some((listen, artist))
        })
        .collect();
    for pair in liked.windows(2) {
        let [(before, from), (after, to)] = [pair[0], pair[1]];
        let gap = after.started_at.duration_since(before.started_at);
        if gap.is_ok_and(|gap| gap <= SUCCESSION_WINDOW) {
            let fade = fade(taste.now, after.started_at, LIKING_HALF_LIFE_DAYS);
            ties.push((from, to, TIE_PER_SUCCESSION * fade));
        }
    }
    for (first, second, strength) in ties {
        if first != second {
            *taste.artists[first].ties.entry(second).or_default() += strength;
            *taste.artists[second].ties.entry(first).or_default() += strength;
        }
    }
}
