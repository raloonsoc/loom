use crate::{Appearance, Rgba};

mod crop;
mod shade;
#[cfg(test)]
mod tests;
mod wash;

use crop::crop;
pub(crate) use crop::name_room;
use shade::Shade;
pub(crate) use wash::{glow_parts, wash_picture};

pub(crate) const PICTURE_HEIGHT: f32 = 652.0;
pub(crate) const FACE_FOCUS: f32 = 0.2;

const CHANNELS: usize = 4;
const CHANNEL_MAX: f32 = 255.0;
const GRAIN_ACROSS: f32 = 0.067_110_56;
const GRAIN_DOWN: f32 = 0.005_837_15;
const GRAIN_SPREAD: f32 = 52.982_918;
const GRAIN_CENTER: f32 = 0.5;
const GRAIN_LEVELS: f32 = 0.98;

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Bitmap {
    pub(crate) width: u16,
    pub(crate) height: u16,
    pub(crate) rgba: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Look {
    pub(crate) appearance: Appearance,
    pub(crate) page: Rgba,
    pub(crate) text: Rgba,
    pub(crate) small_text: Rgba,
    pub(crate) glass: Rgba,
    pub(crate) control: Rgba,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Framing {
    pub(crate) width: f32,
    pub(crate) left: f32,
    pub(crate) focus: f32,
    pub(crate) title_top: f32,
    pub(crate) name_left: Option<f32>,
}

pub(crate) fn prepare(cover: &Bitmap, framing: Framing, look: &Look) -> Option<Bitmap> {
    let page = [look.page.r, look.page.g, look.page.b].map(|channel| byte(channel * CHANNEL_MAX));
    let mut picture = crop(cover, framing, page)?;
    let shade = Shade::over(
        &picture,
        look,
        framing.left / framing.width,
        framing.title_top / PICTURE_HEIGHT,
    );
    let page = page.map(f32::from);
    let sides: Vec<f32> = (0..picture.width)
        .map(|x| shade.side(middle(x, picture.width)))
        .collect();
    let width = usize::from(picture.width);
    for (y, row) in (0..picture.height).zip(picture.rgba.chunks_exact_mut(width * CHANNELS)) {
        let down = middle(y, picture.height);
        let shown = 1.0 - shade.veil(down);
        let alpha = byte(shade.alpha(down) * CHANNEL_MAX);
        let (pixels, _) = row.as_chunks_mut::<CHANNELS>();
        for ((x, pixel), side) in (0..picture.width).zip(pixels).zip(&sides) {
            let kept = shown * (1.0 - side);
            let grain = grain(x, y);
            for (channel, page) in pixel.iter_mut().zip(page) {
                *channel = byte(page + (f32::from(*channel) - page) * kept + grain);
            }
            pixel[CHANNELS - 1] = alpha;
        }
    }
    Some(picture)
}

fn middle(index: u16, count: u16) -> f32 {
    f32::from(index) / f32::from(count.saturating_sub(1).max(1))
}

fn grain(x: u16, y: u16) -> f32 {
    let spread = (f32::from(x) * GRAIN_ACROSS + f32::from(y) * GRAIN_DOWN).fract();
    ((spread * GRAIN_SPREAD).fract() - GRAIN_CENTER) * GRAIN_LEVELS
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and kept between the first and the last level"
)]
fn byte(level: f32) -> u8 {
    level.round().clamp(0.0, CHANNEL_MAX) as u8
}
