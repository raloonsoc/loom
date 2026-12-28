use std::collections::{BTreeMap, BTreeSet};

use super::{DailyMix, Taste, scores, spread};
use crate::split_mix::SplitMix64;

const MIXES: usize = 4;
const MIX_SONGS: usize = 50;
const FEWEST_SONGS: usize = 10;
const LEADERS: usize = 12;
const LEADER_FEWEST_SONGS: usize = 3;
const FEWEST_ARTISTS: usize = 3;
const MOST_ARTISTS: usize = 8;
const CLOSE_ARTISTS_LED: usize = 3;
const ROOM_TO_CHOOSE: usize = MIX_SONGS * 8 / 5;
const LEAST_PER_ARTIST: usize = 8;
const SHARE_PER_ARTIST: usize = 2;
const LEAST_DRAW_WEIGHT: f64 = 1e-6;
const LEAST_DRAW: f64 = 1e-9;
const LEAST_LEADER_LIKING: f64 = 0.1;

fn drawn<T: Copy>(random: &mut SplitMix64, items: &[T], weight: impl Fn(T) -> f64) -> Vec<T> {
    let mut keyed: Vec<(f64, T)> = items
        .iter()
        .map(|&item| {
            let exponent = weight(item).max(LEAST_DRAW_WEIGHT).recip();
            (random.unit().max(LEAST_DRAW).powf(exponent), item)
        })
        .collect();
    keyed.sort_by(|first, second| second.0.total_cmp(&first.0));
    keyed.into_iter().map(|(_, item)| item).collect()
}

struct Builder<'a, 'b> {
    taste: &'a Taste<'b>,
    random: SplitMix64,
    songs_by_artist: BTreeMap<usize, Vec<usize>>,
    ranked: Vec<usize>,
    used: BTreeSet<usize>,
    led: BTreeSet<usize>,
}

struct Group {
    artists: Vec<usize>,
    close: usize,
}

pub(super) fn build(taste: &Taste<'_>, seed: u64) -> Vec<DailyMix> {
    let mut builder = Builder::new(taste, seed);
    (0..MIXES).filter_map(|_| builder.next_mix()).collect()
}

impl<'a, 'b> Builder<'a, 'b> {
    fn new(taste: &'a Taste<'b>, seed: u64) -> Self {
        let mut songs_by_artist: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (index, song) in taste.songs.iter().enumerate() {
            if !scores::offered(song) {
                continue;
            }
            for &artist in &song.artists {
                songs_by_artist.entry(artist).or_default().push(index);
            }
        }
        let mut ranked: Vec<usize> = songs_by_artist.keys().copied().collect();
        ranked.sort_by(|&first, &second| {
            taste.artists[second]
                .liking
                .total_cmp(&taste.artists[first].liking)
        });
        Self {
            taste,
            random: SplitMix64::new(seed),
            songs_by_artist,
            ranked,
            used: BTreeSet::new(),
            led: BTreeSet::new(),
        }
    }

    fn unused(&self, artists: &[usize]) -> BTreeSet<usize> {
        artists
            .iter()
            .filter_map(|artist| self.songs_by_artist.get(artist))
            .flatten()
            .copied()
            .filter(|song| !self.used.contains(song))
            .collect()
    }

    fn can_join(&self, group: &[usize], artist: usize) -> bool {
        !group.contains(&artist)
            && !self.led.contains(&artist)
            && !self.unused(&[artist]).is_empty()
    }

    fn leader(&mut self) -> Option<usize> {
        let leaders: Vec<usize> = self
            .ranked
            .iter()
            .copied()
            .filter(|artist| !self.led.contains(artist))
            .filter(|&artist| self.unused(&[artist]).len() >= LEADER_FEWEST_SONGS)
            .take(LEADERS)
            .collect();
        let taste = self.taste;
        drawn(&mut self.random, &leaders, |artist| {
            taste.artists[artist]
                .liking
                .max(LEAST_LEADER_LIKING)
                .powi(2)
        })
        .first()
        .copied()
    }

    fn neighbour(&mut self, group: &[usize]) -> Option<usize> {
        let mut near: BTreeMap<usize, f64> = BTreeMap::new();
        for (position, &one) in group.iter().enumerate() {
            for (&other, &strength) in &self.taste.artists[one].ties {
                *near.entry(other).or_default() += strength / scores::count(position + 1);
            }
        }
        let candidates: Vec<usize> = near
            .keys()
            .copied()
            .filter(|&artist| self.can_join(group, artist))
            .collect();
        let taste = self.taste;
        drawn(&mut self.random, &candidates, |artist| {
            near[&artist] * (1.0 + taste.artists[artist].liking.max(0.0))
        })
        .first()
        .copied()
    }

    fn group(&mut self, leader: usize) -> Group {
        let mut group = Group {
            artists: vec![leader],
            close: 1,
        };
        while group.artists.len() < MOST_ARTISTS {
            let room = self.unused(&group.artists).len();
            if group.artists.len() >= FEWEST_ARTISTS && room >= ROOM_TO_CHOOSE {
                break;
            }
            let next = if let Some(near) = self.neighbour(&group.artists) {
                group.close += 1;
                Some(near)
            } else if room < MIX_SONGS {
                self.ranked
                    .iter()
                    .copied()
                    .find(|&artist| self.can_join(&group.artists, artist))
            } else {
                None
            };
            let Some(next) = next else {
                break;
            };
            group.artists.push(next);
        }
        group
    }

    fn pick(&mut self, group: &[usize]) -> Vec<usize> {
        let limit = (MIX_SONGS / group.len() * SHARE_PER_ARTIST).max(LEAST_PER_ARTIST);
        let pool: Vec<usize> = self.unused(group).into_iter().collect();
        let taste = self.taste;
        let mut taken: BTreeMap<usize, usize> = BTreeMap::new();
        drawn(&mut self.random, &pool, |song| {
            scores::weight(taste, &taste.songs[song])
        })
        .into_iter()
        .filter(|&song| {
            let main = taste.songs[song]
                .artists
                .iter()
                .find(|artist| group.contains(artist));
            main.is_some_and(|&main| {
                let songs = taken.entry(main).or_default();
                *songs += 1;
                *songs <= limit
            })
        })
        .take(MIX_SONGS)
        .collect()
    }

    fn next_mix(&mut self) -> Option<DailyMix> {
        let leader = self.leader()?;
        let group = self.group(leader);
        let songs = self.pick(&group.artists);
        if songs.len() < FEWEST_SONGS {
            return None;
        }
        self.used.extend(songs.iter().copied());
        self.led.extend(
            group
                .artists
                .iter()
                .take(group.close.min(CLOSE_ARTISTS_LED))
                .copied(),
        );

        let mut present: BTreeMap<usize, usize> = BTreeMap::new();
        for &song in &songs {
            for &artist in &self.taste.songs[song].artists {
                *present.entry(artist).or_default() += 1;
            }
        }
        let mut featuring: Vec<usize> = group
            .artists
            .iter()
            .copied()
            .filter(|&artist| artist != leader && present.contains_key(&artist))
            .collect();
        featuring.sort_by(|first, second| present[second].cmp(&present[first]));

        let tracks = spread::order(self.taste, &songs, &mut self.random)
            .into_iter()
            .map(|song| self.taste.songs[song].track.clone())
            .collect();
        Some(DailyMix {
            artist: self.taste.artists[leader].name.clone(),
            featuring: featuring
                .into_iter()
                .map(|artist| self.taste.artists[artist].name.clone())
                .collect(),
            tracks,
        })
    }
}
