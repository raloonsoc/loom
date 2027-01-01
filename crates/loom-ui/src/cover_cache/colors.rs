use std::cmp::Reverse;
use std::collections::HashMap;
use std::sync::Arc;

use rune::Image;

use crate::Rgba;
use crate::theme::{Appearance, darkens_to_brown, is_vivid, vividness};

const FIRST_FRAME: usize = 0;
const BYTES_PER_PIXEL: usize = 4;
const VISIBLE_ALPHA: u8 = 128;
const BUCKET_SHIFT: u8 = 4;
const CHANNEL_MAX: f64 = 255.0;
const OPAQUE: f32 = 1.0;
const GREY_WEIGHT: f32 = 0.15;
const DISTINCT_DISTANCE: f32 = 0.2;
const LEAST_PAGE_SHARE: f64 = 0.25;

pub const MOST_COLORS: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct CoverTones {
    pub(crate) all: Arc<[Rgba]>,
    dark_page: Option<Rgba>,
}

impl CoverTones {
    pub(crate) fn page(&self, appearance: Appearance) -> Option<Rgba> {
        match appearance {
            Appearance::Dark => self.dark_page,
            Appearance::Light => self.all.first().copied(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CoverColors {
    primary: Rgba,
    all: Arc<[Rgba]>,
    tones: CoverTones,
}

impl CoverColors {
    #[must_use]
    pub fn primary(&self) -> Rgba {
        self.primary
    }

    pub fn iter(&self) -> impl Iterator<Item = Rgba> + Clone + '_ {
        self.all.iter().copied()
    }

    #[must_use]
    pub(crate) fn tones(&self) -> CoverTones {
        self.tones.clone()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum CoverTint {
    Pending,
    Missing,
    Ready(CoverColors),
}

#[derive(Default)]
struct Bucket {
    pixels: u32,
    rgb: [f64; 3],
}

impl Bucket {
    fn add(&mut self, rgb: [u8; 3]) {
        self.pixels += 1;
        for (sum, byte) in self.rgb.iter_mut().zip(rgb) {
            *sum += f64::from(byte);
        }
    }

    #[expect(
        clippy::cast_possible_truncation,
        reason = "the theme stores normalized channels as f32"
    )]
    fn average(&self) -> Rgba {
        let scale = f64::from(self.pixels) * CHANNEL_MAX;
        let [r, g, b] = self.rgb.map(|sum| (sum / scale) as f32);
        Rgba { r, g, b, a: OPAQUE }
    }
}

fn distance(first: Rgba, second: Rgba) -> f32 {
    ((first.r - second.r).powi(2) + (first.g - second.g).powi(2) + (first.b - second.b).powi(2))
        .sqrt()
}

pub(crate) fn extract_colors(image: &Image) -> Option<CoverColors> {
    let frame = image.frame_rgba(FIRST_FRAME)?;
    dominant_colors(&frame.rgba)
}

fn dominant_colors(rgba: &[u8]) -> Option<CoverColors> {
    let mut buckets: HashMap<[u8; 3], Bucket> = HashMap::new();
    for &[r, g, b, alpha] in rgba.as_chunks::<BYTES_PER_PIXEL>().0 {
        if alpha >= VISIBLE_ALPHA {
            let rgb = [r, g, b];
            let key = rgb.map(|channel| channel >> BUCKET_SHIFT);
            buckets.entry(key).or_default().add(rgb);
        }
    }

    let tones = common_and_vivid(&buckets);
    let mut ranked: Vec<_> = buckets.into_iter().collect();
    ranked.sort_unstable_by_key(|(key, bucket)| (Reverse(bucket.pixels), *key));
    let mut picked = Vec::with_capacity(MOST_COLORS);
    for (_, bucket) in ranked {
        let color = bucket.average();
        if picked
            .iter()
            .all(|&chosen| distance(chosen, color) >= DISTINCT_DISTANCE)
        {
            picked.push(color);
        }
        if picked.len() == MOST_COLORS {
            break;
        }
    }
    Some(CoverColors {
        primary: *picked.first()?,
        all: picked.into(),
        tones,
    })
}

fn common_and_vivid(buckets: &HashMap<[u8; 3], Bucket>) -> CoverTones {
    let mut ranked: Vec<_> = buckets
        .iter()
        .map(|(key, bucket)| {
            let color = bucket.average();
            let weight = f64::from(bucket.pixels) * f64::from(GREY_WEIGHT + vividness(color));
            (weight, *key, color)
        })
        .collect();
    ranked.sort_unstable_by(|(one, first, _), (other, second, _)| {
        other.total_cmp(one).then_with(|| first.cmp(second))
    });
    let mut picked: Vec<(Rgba, f64)> = Vec::with_capacity(MOST_COLORS);
    for (weight, _, color) in ranked {
        let near = picked
            .iter_mut()
            .find(|(chosen, _)| distance(*chosen, color) < DISTINCT_DISTANCE);
        if let Some((_, together)) = near {
            *together += weight;
        } else if picked.len() < MOST_COLORS {
            picked.push((color, weight));
        }
    }
    CoverTones {
        dark_page: dark_page(&picked),
        all: picked.into_iter().map(|(color, _)| color).collect(),
    }
}

fn dark_page(picked: &[(Rgba, f64)]) -> Option<Rgba> {
    let &(first, most) = picked.first()?;
    if !darkens_to_brown(first) {
        return Some(first);
    }
    let other = picked
        .iter()
        .filter(|&&(color, weight)| {
            weight >= most * LEAST_PAGE_SHARE && is_vivid(color) && !darkens_to_brown(color)
        })
        .max_by(|(_, one), (_, other)| one.total_cmp(other));
    Some(other.map_or(first, |&(color, _)| color))
}

#[cfg(test)]
mod tests;
