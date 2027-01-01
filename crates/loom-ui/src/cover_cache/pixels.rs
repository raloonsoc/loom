use rune::{FrameRgba, Image};

use super::size::SizedCover;
use super::source::CoverSource;

const FIRST_FRAME: usize = 0;

pub(crate) struct CoverPixels {
    source: CoverSource,
    cover: SizedCover,
    image: Image,
}

impl CoverPixels {
    pub(super) fn new(source: CoverSource, cover: SizedCover, image: Image) -> Self {
        Self {
            source,
            cover,
            image,
        }
    }

    pub(crate) fn read(&self) -> Option<FrameRgba> {
        self.image.frame_rgba(FIRST_FRAME).or_else(|| {
            self.source
                .decode_to_read(&self.cover)?
                .frame_rgba(FIRST_FRAME)
        })
    }
}
