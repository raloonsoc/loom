use std::collections::BTreeMap;

use super::{Taste, scores};
use crate::split_mix::SplitMix64;

const SPREAD_NOISE: f64 = 0.5;
const JITTER: f64 = 0.3;
const LOOK_AHEAD: usize = 40;

fn main_artist(taste: &Taste<'_>, song: usize) -> Option<usize> {
    taste.songs[song].artists.first().copied()
}

pub(super) fn order(taste: &Taste<'_>, songs: &[usize], random: &mut SplitMix64) -> Vec<usize> {
    let mut groups: BTreeMap<Option<usize>, Vec<usize>> = BTreeMap::new();
    for &song in songs {
        groups
            .entry(main_artist(taste, song))
            .or_default()
            .push(song);
    }
    let mut placed: Vec<(f64, usize)> = Vec::with_capacity(songs.len());
    for group in groups.into_values() {
        let offset = random.unit();
        let mut members: Vec<(f64, usize)> = group
            .into_iter()
            .map(|song| (random.unit() * SPREAD_NOISE, song))
            .collect();
        members.sort_by(|first, second| first.0.total_cmp(&second.0));
        let size = scores::count(members.len());
        for (position, (_, song)) in members.into_iter().enumerate() {
            let jitter = (random.unit() - SPREAD_NOISE) * JITTER;
            placed.push(((scores::count(position) + offset + jitter) / size, song));
        }
    }
    placed.sort_by(|first, second| first.0.total_cmp(&second.0));
    separate(taste, placed.into_iter().map(|(_, song)| song).collect())
}

fn separate(taste: &Taste<'_>, mut order: Vec<usize>) -> Vec<usize> {
    for position in 1..order.len() {
        let before = main_artist(taste, order[position - 1]);
        if main_artist(taste, order[position]) != before {
            continue;
        }
        let end = order.len().min(position + LOOK_AHEAD);
        let other = (position + 1..end).find(|&next| main_artist(taste, order[next]) != before);
        if let Some(other) = other {
            let song = order.remove(other);
            order.insert(position, song);
        }
    }
    order
}
