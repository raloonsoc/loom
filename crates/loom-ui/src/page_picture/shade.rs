use super::{Bitmap, CHANNELS, Look, middle};
use crate::{Appearance, Rgba, contrast, luminance, mix};

type Stop = (f32, f32);

const DARK_VEIL: [Stop; 5] = [
    (0.0, 0.10),
    (0.24, 0.16),
    (0.52, 0.66),
    (0.72, 0.94),
    (0.88, 1.0),
];
const LIGHT_VEIL: [Stop; 5] = [
    (0.0, 0.10),
    (0.24, 0.30),
    (0.50, 0.76),
    (0.70, 0.96),
    (0.86, 1.0),
];
const DARK_SIDE: [Stop; 2] = [(0.0, 0.34), (0.60, 0.0)];
const LIGHT_SIDE: [Stop; 2] = [(0.0, 0.55), (0.62, 0.0)];
const TITLE_TOP: f32 = 0.23;
const SMALL_TEXT_TOP: f32 = 0.33;
const TEXT_BOTTOM: f32 = 0.72;
const TEXT_RAMP: f32 = 0.22;
const SOFTNESS: f32 = 0.05;
const SOFTENING: [f32; 9] = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
const TITLE_CONTRAST: f32 = 3.1;
const SAMPLE_SHARE: f32 = 1.0 / 9.0;
const VANISHING: [Stop; 2] = [(0.72, 1.0), (1.0, 0.0)];
const SMALL_TEXT_CONTRAST: f32 = 4.6;
const WHOLE: f32 = 1.0;
const CELLS_ACROSS: usize = 24;
const CELLS_DOWN: usize = 12;
const TRIES: u8 = 100;
const COLORS: usize = 3;

pub(super) struct Shade {
    veil: &'static [Stop],
    side: &'static [Stop],
    text: [Behind; 2],
    vanishes: bool,
}

struct Behind {
    top: f32,
    share: f32,
}

impl Behind {
    fn veil(&self, down: f32) -> f32 {
        let ramp = ((down - self.top + TEXT_RAMP) / TEXT_RAMP).clamp(0.0, 1.0);
        self.share * ramp * ramp * (3.0 - 2.0 * ramp)
    }
}

impl Shade {
    pub(super) fn over(cover: &Bitmap, look: &Look) -> Self {
        let (veil, side) = match look.appearance {
            Appearance::Dark => (DARK_VEIL.as_slice(), DARK_SIDE.as_slice()),
            Appearance::Light => (LIGHT_VEIL.as_slice(), LIGHT_SIDE.as_slice()),
        };
        Self {
            veil,
            side,
            text: [
                (TITLE_TOP, look.text, TITLE_CONTRAST),
                (SMALL_TEXT_TOP, look.small_text, SMALL_TEXT_CONTRAST),
            ]
            .map(|(top, text, needed)| Behind {
                top,
                share: share_behind(&cells(cover, top), look.page, text, needed),
            }),
            vanishes: look.page.a < WHOLE,
        }
    }

    pub(super) fn veil(&self, down: f32) -> f32 {
        let around = SOFTENING.map(|offset| self.sharp_veil(down + offset * SOFTNESS));
        around.iter().sum::<f32>() * SAMPLE_SHARE
    }

    fn sharp_veil(&self, down: f32) -> f32 {
        self.text
            .iter()
            .map(|behind| behind.veil(down))
            .fold(along(self.veil, down), f32::max)
    }

    pub(super) fn side(&self, across: f32) -> f32 {
        along(self.side, across)
    }

    pub(super) fn alpha(&self, down: f32) -> f32 {
        if self.vanishes {
            along(&VANISHING, down)
        } else {
            WHOLE
        }
    }
}

fn along(stops: &[Stop], at: f32) -> f32 {
    let next = stops.partition_point(|&(place, _)| place <= at);
    let before = next.checked_sub(1).and_then(|index| stops.get(index));
    match (before, stops.get(next)) {
        (Some(&(from, start)), Some(&(to, end))) => {
            start + (end - start) * (at - from) / (to - from)
        }
        (Some(&(_, share)), None) | (None, Some(&(_, share))) => share,
        (None, None) => 0.0,
    }
}

fn share_behind(cells: &[Rgba], page: Rgba, text: Rgba, needed: f32) -> f32 {
    let page = Rgba { a: WHOLE, ..page };
    let ink = luminance(text);
    let readable = |color: Rgba, share: f32| {
        let shaded = mix(color, page, share);
        (luminance(shaded) < ink) == (luminance(page) < ink) && contrast(text, shaded) >= needed
    };
    cells.iter().fold(0.0, |share, &color| {
        if readable(color, share) {
            return share;
        }
        (0..=TRIES)
            .map(|step| f32::from(step) / f32::from(TRIES))
            .find(|&tried| tried > share && readable(color, tried))
            .unwrap_or(WHOLE)
    })
}

fn cells(cover: &Bitmap, top: f32) -> Vec<Rgba> {
    let width = usize::from(cover.width);
    let rows: Vec<&[u8]> = (0..cover.height)
        .zip(cover.rgba.chunks_exact(width * CHANNELS))
        .filter(|&(y, _)| (top..=TEXT_BOTTOM).contains(&middle(y, cover.height)))
        .map(|(_, row)| row)
        .collect();
    rows.chunks(rows.len().div_ceil(CELLS_DOWN).max(1))
        .flat_map(|band| {
            let columns = width.div_ceil(CELLS_ACROSS);
            (0..width)
                .step_by(columns)
                .map(move |start| average(band, start, columns))
        })
        .collect()
}

fn average(band: &[&[u8]], start: usize, columns: usize) -> Rgba {
    let mut sums = [0.0_f32; COLORS];
    let mut count = 0.0_f32;
    for row in band {
        let (pixels, _) = row.as_chunks::<CHANNELS>();
        for pixel in pixels.iter().skip(start).take(columns) {
            count += 1.0;
            for (sum, &channel) in sums.iter_mut().zip(pixel) {
                *sum += f32::from(channel);
            }
        }
    }
    let [r, g, b] = sums.map(|sum| sum / (count.max(1.0) * f32::from(u8::MAX)));
    Rgba { r, g, b, a: WHOLE }
}
