use std::ops::Range;

use super::{Bitmap, CHANNEL_MAX, CHANNELS, byte, middle};
use crate::theme::Wash;

const WASH_WIDTH: u16 = 640;
const WASH_HEIGHT: u16 = 400;
const PART: u16 = 20;
const UNSEEN: f32 = 0.5 / CHANNEL_MAX;
const SCATTER_ACROSS: u32 = 374_761_393;
const SCATTER_DOWN: u32 = 668_265_263;
const SCATTER_AGAIN: u32 = 1_274_126_177;
const SCATTER_SHIFT: u32 = 15;
const NOISE_LEVELS: f32 = 256.0;
const NOISE_CENTER: f32 = 0.5;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GlowPart {
    pub(crate) from: [f32; 2],
    pub(crate) to: [f32; 2],
    pub(crate) picture: Bitmap,
}

pub(crate) fn wash_picture(wash: &Wash) -> Bitmap {
    paint(wash, 0..WASH_WIDTH, 0..WASH_HEIGHT)
}

pub(crate) fn glow_parts(wash: &Wash) -> Vec<GlowPart> {
    if wash.ground().a < 1.0 {
        return vec![part(wash, 0..WASH_WIDTH, 0..WASH_HEIGHT)];
    }
    let mut areas: Vec<(Range<u16>, Range<u16>)> = Vec::new();
    for rows in parts(WASH_HEIGHT) {
        for columns in glowing(wash, &rows) {
            match areas
                .iter_mut()
                .find(|(across, down)| *across == columns && down.end == rows.start)
            {
                Some((_, down)) => down.end = rows.end,
                None => areas.push((columns, rows.clone())),
            }
        }
    }
    areas
        .into_iter()
        .map(|(columns, rows)| part(wash, columns, rows))
        .collect()
}

fn parts(length: u16) -> impl Iterator<Item = Range<u16>> {
    (0..length.div_ceil(PART)).map(move |index| index * PART..((index + 1) * PART).min(length))
}

fn glowing(wash: &Wash, rows: &Range<u16>) -> Vec<Range<u16>> {
    let mut lit: Vec<Range<u16>> = Vec::new();
    for columns in parts(WASH_WIDTH).filter(|columns| shows(wash, columns, rows)) {
        match lit.last_mut() {
            Some(last) if last.end == columns.start => last.end = columns.end,
            _ => lit.push(columns),
        }
    }
    lit
}

fn shows(wash: &Wash, columns: &Range<u16>, rows: &Range<u16>) -> bool {
    let from = [
        middle(columns.start, WASH_WIDTH),
        middle(rows.start, WASH_HEIGHT),
    ];
    let to = [
        middle(columns.end - 1, WASH_WIDTH),
        middle(rows.end - 1, WASH_HEIGHT),
    ];
    wash.strongest_glow(from, to) >= UNSEEN
}

fn part(wash: &Wash, columns: Range<u16>, rows: Range<u16>) -> GlowPart {
    let place = |x: u16, y: u16| {
        [
            f32::from(x) / f32::from(WASH_WIDTH),
            f32::from(y) / f32::from(WASH_HEIGHT),
        ]
    };
    GlowPart {
        from: place(columns.start, rows.start),
        to: place(columns.end, rows.end),
        picture: paint(wash, columns, rows),
    }
}

fn paint(wash: &Wash, columns: Range<u16>, rows: Range<u16>) -> Bitmap {
    let (width, height) = (columns.end - columns.start, rows.end - rows.start);
    let mut rgba = Vec::with_capacity(usize::from(width) * usize::from(height) * CHANNELS);
    for y in rows {
        let down = middle(y, WASH_HEIGHT);
        for x in columns.clone() {
            let across = middle(x, WASH_WIDTH);
            let color = wash.at(across, down);
            let noise = scattered(x, y);
            rgba.extend([color.r, color.g, color.b].map(|level| byte(level * CHANNEL_MAX + noise)));
            rgba.push(byte(color.a * CHANNEL_MAX));
        }
    }
    Bitmap {
        width,
        height,
        rgba,
    }
}

fn scattered(x: u16, y: u16) -> f32 {
    let place = u32::from(x)
        .wrapping_mul(SCATTER_ACROSS)
        .wrapping_add(u32::from(y).wrapping_mul(SCATTER_DOWN));
    let mixed = (place ^ (place >> SCATTER_SHIFT)).wrapping_mul(SCATTER_AGAIN);
    let [level, ..] = (mixed ^ (mixed >> SCATTER_SHIFT)).to_be_bytes();
    f32::from(level) / NOISE_LEVELS - NOISE_CENTER
}
