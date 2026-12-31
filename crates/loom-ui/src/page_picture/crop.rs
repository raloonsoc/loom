use super::{Bitmap, CHANNELS, Framing, PICTURE_HEIGHT, byte};

const FEWEST_ROWS: f32 = 300.0;
const LONGEST_SIDE: f32 = 8192.0;
const PIXEL_CENTER: f32 = 0.5;
const COLORS: usize = 3;

struct Along {
    first: usize,
    second: usize,
    share: f32,
}

pub(super) fn crop(cover: &Bitmap, framing: Framing, page: [u8; COLORS]) -> Option<Bitmap> {
    let [width, height] = [cover.width, cover.height].map(f32::from);
    let expected = usize::from(cover.width) * usize::from(cover.height) * CHANNELS;
    if expected == 0
        || cover.rgba.len() != expected
        || !framing.width.is_finite()
        || framing.width <= 0.0
    {
        return None;
    }
    let points = (framing.width / width).max(PICTURE_HEIGHT / height);
    let shown = [framing.width / points, PICTURE_HEIGHT / points];
    let start = [
        ((width - shown[0]) / 2.0).round(),
        ((height - shown[1]) * framing.focus).round(),
    ];
    let rows = shown[1].max(FEWEST_ROWS);
    let columns = (rows * framing.width / PICTURE_HEIGHT).min(LONGEST_SIDE);
    let across = along(columns, shown[0], start[0], cover.width);
    let down = along(rows, shown[1], start[1], cover.height);
    let page = page.map(f32::from);
    let (pixels, _) = cover.rgba.as_chunks::<CHANNELS>();
    let stride = usize::from(cover.width);
    let mut rgba = Vec::with_capacity(across.len() * down.len() * CHANNELS);
    for row in &down {
        let above = pixels.get(row.first * stride..)?;
        let below = pixels.get(row.second * stride..)?;
        for column in &across {
            let top = between(above[column.first], above[column.second], column.share);
            let bottom = between(below[column.first], below[column.second], column.share);
            let blended: [f32; CHANNELS] =
                std::array::from_fn(|index| top[index] + (bottom[index] - top[index]) * row.share);
            let [red, green, blue, alpha] = blended;
            let cover_share = alpha / f32::from(u8::MAX);
            for (color, page) in [red, green, blue].into_iter().zip(page) {
                rgba.push(byte(page + (color - page) * cover_share));
            }
            rgba.push(u8::MAX);
        }
    }
    Some(Bitmap {
        width: u16::try_from(across.len()).ok()?,
        height: u16::try_from(down.len()).ok()?,
        rgba,
    })
}

fn between(from: [u8; CHANNELS], to: [u8; CHANNELS], share: f32) -> [f32; CHANNELS] {
    std::array::from_fn(|index| {
        let [from, to] = [from[index], to[index]].map(f32::from);
        from + (to - from) * share
    })
}

fn along(count: f32, shown: f32, start: f32, size: u16) -> Vec<Along> {
    let count = whole(count).max(1);
    let step = if (shown - f32::from(count)).abs() < 1.0 {
        1.0
    } else {
        shown / f32::from(count)
    };
    let last = size.saturating_sub(1);
    (0..count)
        .map(|index| {
            let at = (start + (f32::from(index) + PIXEL_CENTER) * step - PIXEL_CENTER)
                .clamp(0.0, f32::from(last));
            let first = whole(at.floor()).min(last);
            Along {
                first: first.into(),
                second: first.saturating_add(1).min(last).into(),
                share: at.fract(),
            }
        })
        .collect()
}

#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "the value is rounded and kept inside the longest side of a picture"
)]
fn whole(length: f32) -> u16 {
    length.round().clamp(0.0, LONGEST_SIDE) as u16
}
