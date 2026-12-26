use std::sync::Arc;

use rune::{Image, ImageCache};

const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const GIF_SIGNATURE: &[u8] = b"GIF8";
const RIFF_SIGNATURE: &[u8] = b"RIFF";
const WEBP_SIGNATURE: &[u8] = b"WEBP";
const WEBP_SIGNATURE_OFFSET: usize = 8;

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
    if !supported(&bytes) {
        return None;
    }
    let image = images.load(bytes);
    match image.wait() {
        Ok(_) => Some(image),
        Err(error) => {
            tracing::debug!(%error, "cover could not be decoded");
            None
        }
    }
}
