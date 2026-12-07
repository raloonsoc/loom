use gpui_kit::{Image, ImageFormat};

const JPEG_SIGNATURE: &[u8] = &[0xFF, 0xD8, 0xFF];
const PNG_SIGNATURE: &[u8] = &[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1A, b'\n'];
const GIF_SIGNATURE: &[u8] = b"GIF8";
const RIFF_SIGNATURE: &[u8] = b"RIFF";
const WEBP_SIGNATURE: &[u8] = b"WEBP";
const WEBP_SIGNATURE_OFFSET: usize = 8;

fn image_format(bytes: &[u8]) -> Option<ImageFormat> {
    if bytes.starts_with(JPEG_SIGNATURE) {
        return Some(ImageFormat::Jpeg);
    }
    if bytes.starts_with(PNG_SIGNATURE) {
        return Some(ImageFormat::Png);
    }
    if bytes.starts_with(GIF_SIGNATURE) {
        return Some(ImageFormat::Gif);
    }
    let is_webp = bytes.starts_with(RIFF_SIGNATURE)
        && bytes
            .get(WEBP_SIGNATURE_OFFSET..)
            .is_some_and(|rest| rest.starts_with(WEBP_SIGNATURE));

    is_webp.then_some(ImageFormat::Webp)
}

pub(in crate::app_shell) fn image_from_bytes(bytes: Vec<u8>) -> Option<Image> {
    let format = image_format(&bytes)?;

    Some(Image::from_bytes(format, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recognises_the_cover_formats_servers_send() {
        let cases: [(&[u8], ImageFormat); 4] = [
            (&[0xFF, 0xD8, 0xFF, 0xE0], ImageFormat::Jpeg),
            (b"\x89PNG\r\n\x1a\n\0\0", ImageFormat::Png),
            (b"GIF89a", ImageFormat::Gif),
            (b"RIFF\0\0\0\0WEBPVP8 ", ImageFormat::Webp),
        ];

        for (bytes, expected) in cases {
            assert_eq!(image_format(bytes), Some(expected));
        }
    }

    #[test]
    fn rejects_bytes_that_are_not_an_image() {
        assert_eq!(image_format(b"<!doctype html>"), None);
        assert_eq!(image_format(b"RIFF\0\0\0\0WAVE"), None);
        assert!(image_from_bytes(Vec::new()).is_none());
    }
}
