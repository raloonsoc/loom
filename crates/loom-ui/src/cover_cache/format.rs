use std::num::NonZeroU16;
use std::sync::Arc;

use rune::{Image, ImageCache, ImageLimits};

const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const GIF_SIGNATURE: &[u8] = b"GIF8";
const RIFF_SIGNATURE: &[u8] = b"RIFF";
const WEBP_SIGNATURE: &[u8] = b"WEBP";
const WEBP_SIGNATURE_OFFSET: usize = 8;
const ONE_PIXEL_PER_POINT: f32 = 1.0;

pub(crate) fn supported(bytes: &[u8]) -> bool {
    bytes.starts_with(JPEG_SIGNATURE)
        || bytes.starts_with(PNG_SIGNATURE)
        || bytes.starts_with(GIF_SIGNATURE)
        || (bytes.starts_with(RIFF_SIGNATURE)
            && bytes
                .get(WEBP_SIGNATURE_OFFSET..)
                .is_some_and(|rest| rest.starts_with(WEBP_SIGNATURE)))
}

pub(crate) fn decode(images: &ImageCache, bytes: Arc<[u8]>) -> Option<Image> {
    supported(&bytes)
        .then(|| images.load(bytes))
        .and_then(once_decoded)
}

pub(super) fn decode_within(
    images: &ImageCache,
    bytes: Arc<[u8]>,
    side: NonZeroU16,
    limits: ImageLimits,
) -> Option<Image> {
    supported(&bytes)
        .then(|| {
            images.load_scaled_with_limits(
                bytes,
                f32::from(side.get()),
                ONE_PIXEL_PER_POINT,
                limits,
            )
        })
        .and_then(once_decoded)
}

fn once_decoded(image: Image) -> Option<Image> {
    match image.wait() {
        Ok(_) => Some(image),
        Err(error) => {
            tracing::debug!(%error, "cover could not be decoded");
            None
        }
    }
}
