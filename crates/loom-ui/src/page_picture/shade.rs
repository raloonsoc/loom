use std::ops::RangeInclusive;

use super::{Bitmap, CHANNELS, Look, middle};
use crate::{Appearance, Rgba, contrast, luminance, mix};

type Stop = (f32, f32);

const LEAST_VEIL: f32 = 0.10;
const DARK_VEIL: [Stop; 5] = [
    (0.08, LEAST_VEIL),
    (0.30, 0.16),
    (0.56, 0.66),
    (0.74, 0.94),
    (0.89, 1.0),
];
const LIGHT_VEIL: [Stop; 5] = [
    (0.08, LEAST_VEIL),
    (0.30, 0.30),
    (0.54, 0.76),
    (0.72, 0.96),
    (0.87, 1.0),
];
const DARK_SIDE: [Stop; 2] = [(0.0, 0.34), (0.60, 0.0)];
const LIGHT_SIDE: [Stop; 2] = [(0.0, 0.55), (0.62, 0.0)];
const SMALL_TEXT_TOP: f32 = 0.38;
const TEXT_BOTTOM: f32 = 0.74;
const TEXT_RAMP: f32 = 0.20;
const TITLE_BAR_BOTTOM: f32 = 0.10;
const TITLE_BAR_RAMP: f32 = 0.32;
const SIDEBAR_RAMP: f32 = 0.12;
const SOFTNESS: f32 = 0.05;
const SOFTENING: [f32; 9] = [-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0];
const TITLE_CONTRAST: f32 = 3.1;
const SAMPLE_SHARE: f32 = 1.0 / 9.0;
const VANISHING: [Stop; 2] = [(0.74, 1.0), (1.0, 0.0)];
const SMALL_TEXT_CONTRAST: f32 = 4.6;
const WHOLE: f32 = 1.0;
const ACROSS: RangeInclusive<f32> = 0.0..=WHOLE;
const CELLS_ACROSS: usize = 24;
const CELLS_DOWN: usize = 12;
const TRIES: u8 = 100;
const COLORS: usize = 3;

pub(super) struct Shade {
    veil: &'static [Stop],
    side: &'static [Stop],
    text: [Behind; 2],
    title_bar: f32,
    sidebar: f32,
    page_left: f32,
    vanishes: bool,
}

struct Behind {
    top: f32,
    share: f32,
}

impl Behind {
    fn veil(&self, down: f32) -> f32 {
        let ramp = ((down - self.top + TEXT_RAMP) / TEXT_RAMP).clamp(0.0, 1.0);
        self.share * smooth(ramp)
    }
}

pub(super) fn smooth(at: f32) -> f32 {
    let at = at.clamp(0.0, 1.0);
    at * at * (3.0 - 2.0 * at)
}

impl Shade {
    pub(super) fn over(cover: &Bitmap, look: &Look, page_left: f32, title_top: f32) -> Self {
        let (veil, side) = match look.appearance {
            Appearance::Dark => (DARK_VEIL.as_slice(), DARK_SIDE.as_slice()),
            Appearance::Light => (LIGHT_VEIL.as_slice(), LIGHT_SIDE.as_slice()),
        };
        let page = Rgba {
            a: WHOLE,
            ..look.page
        };
        let start = side.first().map_or(0.0, |&(_, share)| share);
        let kept = (WHOLE - LEAST_VEIL) * (WHOLE - start);
        let glass = Rgba {
            a: WHOLE,
            ..look.glass
        };
        let under_the_sidebar: Vec<Rgba> = cells(cover, 0.0..=TEXT_BOTTOM, 0.0..=page_left)
            .into_iter()
            .map(|color| mix(color, page, WHOLE - kept))
            .collect();
        Self {
            veil,
            side,
            text: [
                (title_top, look.text, TITLE_CONTRAST),
                (SMALL_TEXT_TOP, look.small_text, SMALL_TEXT_CONTRAST),
            ]
            .map(|(top, text, needed)| Behind {
                top,
                share: share_behind(&cells(cover, top..=TEXT_BOTTOM, ACROSS), page, |shaded| {
                    reads(text, shaded, page, needed)
                }),
            }),
            title_bar: share_behind(
                &cells(cover, 0.0..=TITLE_BAR_BOTTOM, ACROSS),
                page,
                |shaded| {
                    let control = Rgba {
                        a: WHOLE,
                        ..look.control
                    };
                    [shaded, mix(shaded, control, look.control.a)]
                        .into_iter()
                        .all(|shown| reads(look.text, shown, page, SMALL_TEXT_CONTRAST))
                },
            ),
            sidebar: share_behind(&under_the_sidebar, page, |shaded| {
                let shown = mix(shaded, glass, look.glass.a);
                reads(look.small_text, shown, page, SMALL_TEXT_CONTRAST)
            }),
            page_left,
            vanishes: look.page.a < WHOLE,
        }
    }

    pub(super) fn veil(&self, down: f32) -> f32 {
        let around = SOFTENING.map(|offset| self.sharp_veil(down + offset * SOFTNESS));
        around.iter().sum::<f32>() * SAMPLE_SHARE
    }

    fn sharp_veil(&self, down: f32) -> f32 {
        let under_the_title_bar =
            self.title_bar * (WHOLE - smooth((down - TITLE_BAR_BOTTOM) / TITLE_BAR_RAMP));
        let behind_text = self
            .text
            .iter()
            .map(|behind| behind.veil(down))
            .fold(along(self.veil, down), f32::max);
        WHOLE - (WHOLE - behind_text) * (WHOLE - under_the_title_bar)
    }

    pub(super) fn side(&self, across: f32) -> f32 {
        let beside = (across - self.page_left).max(0.0);
        let shade = along(self.side, beside / (WHOLE - self.page_left));
        let under_the_sidebar = self.sidebar * (WHOLE - smooth(beside / SIDEBAR_RAMP));
        WHOLE - (WHOLE - shade) * (WHOLE - under_the_sidebar)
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

fn reads(text: Rgba, behind: Rgba, page: Rgba, needed: f32) -> bool {
    let ink = luminance(text);
    (luminance(behind) < ink) == (luminance(page) < ink) && contrast(text, behind) >= needed
}

fn share_behind(cells: &[Rgba], page: Rgba, readable: impl Fn(Rgba) -> bool) -> f32 {
    cells.iter().fold(0.0, |share, &color| {
        if readable(mix(color, page, share)) {
            return share;
        }
        (0..=TRIES)
            .map(|step| f32::from(step) / f32::from(TRIES))
            .find(|&tried| tried > share && readable(mix(color, page, tried)))
            .unwrap_or(WHOLE)
    })
}

fn cells(cover: &Bitmap, down: RangeInclusive<f32>, across: RangeInclusive<f32>) -> Vec<Rgba> {
    let width = usize::from(cover.width);
    let rows: Vec<&[u8]> = (0..cover.height)
        .zip(cover.rgba.chunks_exact(width * CHANNELS))
        .filter(|&(y, _)| down.contains(&middle(y, cover.height)))
        .map(|(_, row)| row)
        .collect();
    let columns = width.div_ceil(CELLS_ACROSS);
    let starts: Vec<usize> = (0..cover.width)
        .filter(|&x| across.contains(&middle(x, cover.width)))
        .map(usize::from)
        .step_by(columns)
        .collect();
    rows.chunks(rows.len().div_ceil(CELLS_DOWN).max(1))
        .flat_map(|band| starts.iter().map(|&start| average(band, start, columns)))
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
