use rune::{GpuBudget, Image, ImageLimits};

const SHOWN_AGAIN_WITHOUT_DECODING: bool = cfg!(target_os = "macos");
const HELD_OFF_SCREEN: u64 = 16 * 1024 * 1024;
const RECLAIMABLE_OFF_SCREEN: u64 = 128 * 1024 * 1024;
const BYTES_PER_PIXEL: usize = 4;

pub(super) const fn limits() -> ImageLimits {
    ImageLimits::new().with_gpu_only(SHOWN_AGAIN_WITHOUT_DECODING)
}

pub(crate) fn budget() -> Option<GpuBudget> {
    SHOWN_AGAIN_WITHOUT_DECODING.then_some(GpuBudget {
        resident: HELD_OFF_SCREEN,
        volatile: RECLAIMABLE_OFF_SCREEN,
    })
}

pub(super) fn weight(image: &Image) -> usize {
    let [width, height] = image.size().unwrap_or_default();
    let painted = usize::try_from(width)
        .unwrap_or(usize::MAX)
        .saturating_mul(usize::try_from(height).unwrap_or(usize::MAX))
        .saturating_mul(BYTES_PER_PIXEL);
    image.decoded_bytes().max(painted)
}
