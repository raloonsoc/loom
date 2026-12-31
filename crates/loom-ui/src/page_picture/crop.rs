use super::shade::smooth;
use super::{Bitmap, CHANNELS, Framing, PICTURE_HEIGHT, byte};

const FEWEST_ROWS: f32 = 300.0;
const LONGEST_SIDE: f32 = 8192.0;
const PIXEL_CENTER: f32 = 0.5;
const COLORS: usize = 3;
const TALL: f32 = 1.1;
const TALL_ROWS_SHOWN: f32 = 0.62;
const ROOM_FOR_THE_NAME: f32 = 420.0;
const FACE_LEFT: f32 = 0.3;
const MELTING: f32 = 0.42;

struct Placed {
    left: f32,
    points: f32,
    start: [f32; 2],
    melting: f32,
}

impl Placed {
    fn new([width, height]: [f32; 2], framing: Framing) -> Self {
        if let Some(name_left) = framing.name_left.filter(|_| height > width * TALL) {
            let shape = width / height;
            let widest = PICTURE_HEIGHT / TALL_ROWS_SHOWN * shape;
            let beside_the_name =
                (framing.width - name_left - ROOM_FOR_THE_NAME) / (1.0 - FACE_LEFT);
            let across = beside_the_name.clamp(PICTURE_HEIGHT * shape, widest);
            return Self {
                left: (framing.width - across).max(0.0),
                points: across / width,
                start: [0.0, 0.0],
                melting: across * MELTING,
            };
        }
        let points = (framing.width / width).max(PICTURE_HEIGHT / height);
        Self {
            left: 0.0,
            points,
            start: [
                ((width - framing.width / points) / 2.0).round(),
                ((height - PICTURE_HEIGHT / points) * framing.focus).round(),
            ],
            melting: 0.0,
        }
    }

    fn kept(&self, at: f32) -> f32 {
        if self.melting <= 0.0 {
            return 1.0;
        }
        smooth((at - self.left) / self.melting)
    }
}

pub(crate) fn name_room(photo: [u32; 2], framing: Framing) -> f32 {
    let photo = photo.map(|side| u16::try_from(side).unwrap_or(u16::MAX).max(1));
    let placed = Placed::new(photo.map(f32::from), framing);
    let end = if placed.melting > 0.0 {
        placed.left + (framing.width - placed.left) * FACE_LEFT
    } else {
        framing.width
    };
    end - framing.name_left.unwrap_or_default()
}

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
    let placed = Placed::new([width, height], framing);
    let shown = [framing.width, PICTURE_HEIGHT].map(|length| length / placed.points);
    let start = [
        placed.start[0] - placed.left / placed.points,
        placed.start[1],
    ];
    let rows = shown[1].max(FEWEST_ROWS);
    let columns = (rows * framing.width / PICTURE_HEIGHT).min(LONGEST_SIDE);
    let across = along(columns, shown[0], start[0], cover.width);
    let kept: Vec<f32> = (0..whole(columns).max(1))
        .map(|column| (f32::from(column) + PIXEL_CENTER) * framing.width / columns)
        .map(|at| placed.kept(at))
        .collect();
    let down = along(rows, shown[1], start[1], cover.height);
    let page = page.map(f32::from);
    let (pixels, _) = cover.rgba.as_chunks::<CHANNELS>();
    let stride = usize::from(cover.width);
    let mut rgba = Vec::with_capacity(across.len() * down.len() * CHANNELS);
    for row in &down {
        let above = pixels.get(row.first * stride..)?;
        let below = pixels.get(row.second * stride..)?;
        for (column, kept) in across.iter().zip(&kept) {
            let top = between(above[column.first], above[column.second], column.share);
            let bottom = between(below[column.first], below[column.second], column.share);
            let blended: [f32; CHANNELS] =
                std::array::from_fn(|index| top[index] + (bottom[index] - top[index]) * row.share);
            let [red, green, blue, alpha] = blended;
            let cover_share = kept * alpha / f32::from(u8::MAX);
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
