use super::{Bitmap, CHANNEL_MAX, CHANNELS, byte, middle};
use crate::theme::Wash;

const WASH_WIDTH: u16 = 640;
const WASH_HEIGHT: u16 = 400;
const SCATTER_ACROSS: u32 = 374_761_393;
const SCATTER_DOWN: u32 = 668_265_263;
const SCATTER_AGAIN: u32 = 1_274_126_177;
const SCATTER_SHIFT: u32 = 15;
const NOISE_LEVELS: f32 = 256.0;
const NOISE_CENTER: f32 = 0.5;

pub(crate) fn wash_picture(wash: &Wash) -> Bitmap {
    let mut rgba =
        Vec::with_capacity(usize::from(WASH_WIDTH) * usize::from(WASH_HEIGHT) * CHANNELS);
    for y in 0..WASH_HEIGHT {
        let down = middle(y, WASH_HEIGHT);
        for x in 0..WASH_WIDTH {
            let across = middle(x, WASH_WIDTH);
            let color = wash.at(across, down);
            let noise = scattered(x, y);
            rgba.extend([color.r, color.g, color.b].map(|level| byte(level * CHANNEL_MAX + noise)));
            rgba.push(byte(color.a * CHANNEL_MAX));
        }
    }
    Bitmap {
        width: WASH_WIDTH,
        height: WASH_HEIGHT,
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
