use std::num::NonZeroU32;

use loom_domain::CoverArtId;
use loom_subsonic::{ErrorCode, SubsonicError};
use rune::image::encode_png_rgba8;

const TILES: u32 = 8;
const HUES: u32 = 5;
const HUE_STEP: u32 = 45;
const BRIGHTEST: u32 = 255;

pub(super) fn draw(id: &CoverArtId, size: NonZeroU32) -> Result<Vec<u8>, SubsonicError> {
    let size = size.get();
    let seed = id.as_ref().bytes().map(u32::from).sum::<u32>();
    let pixels: Vec<u8> = (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let tile = (x * TILES / size + y * TILES / size + seed) % HUES;
            [
                tile * HUE_STEP,
                x * BRIGHTEST / size,
                BRIGHTEST - y * BRIGHTEST / size,
                BRIGHTEST,
            ]
        })
        .map(|channel| u8::try_from(channel).unwrap_or(u8::MAX))
        .collect();
    encode_png_rgba8(size, size, &pixels).map_err(|error| SubsonicError::Server {
        code: ErrorCode::Generic,
        message: Some(error.to_string()),
    })
}
