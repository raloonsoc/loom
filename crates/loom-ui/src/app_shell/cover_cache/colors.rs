use std::collections::HashMap;

use gpui_kit::Rgba;

const BYTES_PER_PIXEL: usize = 4;
const VISIBLE_ALPHA: u8 = 128;
const BUCKET_SHIFT: u8 = 4;
const MOST_COLORS: usize = 4;
const DISTINCT_DISTANCE: f32 = 0.2;
const CHANNEL_MAX: f32 = 255.0;
const OPAQUE: f32 = 1.0;

#[derive(Default)]
struct Bucket {
    pixels: u32,
    red: u64,
    green: u64,
    blue: u64,
}

impl Bucket {
    fn add(&mut self, [red, green, blue]: [u8; 3]) {
        self.pixels += 1;
        self.red += u64::from(red);
        self.green += u64::from(green);
        self.blue += u64::from(blue);
    }

    #[expect(
        clippy::cast_precision_loss,
        reason = "channel sums of a cover stay far below f32's exact integer range per pixel count"
    )]
    fn average(&self) -> Rgba {
        let pixels = self.pixels as f32 * CHANNEL_MAX;
        Rgba {
            r: self.red as f32 / pixels,
            g: self.green as f32 / pixels,
            b: self.blue as f32 / pixels,
            a: OPAQUE,
        }
    }
}

fn bucket_of([red, green, blue]: [u8; 3]) -> [u8; 3] {
    [
        red >> BUCKET_SHIFT,
        green >> BUCKET_SHIFT,
        blue >> BUCKET_SHIFT,
    ]
}

fn distance(first: Rgba, second: Rgba) -> f32 {
    ((first.r - second.r).powi(2) + (first.g - second.g).powi(2) + (first.b - second.b).powi(2))
        .sqrt()
}

pub(in crate::app_shell) fn dominant_colors(bgra: &[u8]) -> Vec<Rgba> {
    let mut buckets: HashMap<[u8; 3], Bucket> = HashMap::new();
    for pixel in bgra.chunks_exact(BYTES_PER_PIXEL) {
        let &[blue, green, red, alpha] = pixel else {
            continue;
        };
        if alpha < VISIBLE_ALPHA {
            continue;
        }
        let rgb = [red, green, blue];
        buckets.entry(bucket_of(rgb)).or_default().add(rgb);
    }

    let mut ranked: Vec<Bucket> = buckets.into_values().collect();
    ranked.sort_by(|first, second| second.pixels.cmp(&first.pixels));
    ranked
        .iter()
        .map(Bucket::average)
        .fold(Vec::with_capacity(MOST_COLORS), |mut picked, color| {
            let distinct = picked
                .iter()
                .all(|&chosen| distance(chosen, color) >= DISTINCT_DISTANCE);
            if distinct && picked.len() < MOST_COLORS {
                picked.push(color);
            }
            picked
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: [u8; 4] = [0x20, 0x20, 0xe0, 0xff];
    const BLUE: [u8; 4] = [0xe0, 0x30, 0x20, 0xff];
    const GREEN: [u8; 4] = [0x30, 0xd0, 0x30, 0xff];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    fn image(parts: &[([u8; 4], usize)]) -> Vec<u8> {
        parts
            .iter()
            .flat_map(|&(pixel, count)| std::iter::repeat_n(pixel, count))
            .flatten()
            .collect()
    }

    fn is_red(color: Rgba) -> bool {
        color.r > color.g && color.r > color.b
    }

    fn is_blue(color: Rgba) -> bool {
        color.b > color.r && color.b > color.g
    }

    #[test]
    fn a_mostly_red_cover_with_a_blue_corner_leads_with_red() {
        let colors = dominant_colors(&image(&[(RED, 80), (BLUE, 20)]));

        assert!(
            colors.first().is_some_and(|&color| is_red(color)),
            "{colors:?}"
        );
        assert!(colors.iter().any(|&color| is_blue(color)), "{colors:?}");
    }

    #[test]
    fn transparent_pixels_do_not_count() {
        let colors = dominant_colors(&image(&[(CLEAR, 60), (GREEN, 40)]));

        assert_eq!(colors.len(), 1);
        assert!(
            colors
                .iter()
                .all(|color| color.g > color.r && color.g > color.b)
        );
    }

    #[test]
    fn near_identical_shades_collapse_into_one_color() {
        let shade = [RED[0], RED[1], RED[2] - 0x10, RED[3]];

        let colors = dominant_colors(&image(&[(RED, 50), (shade, 50)]));

        assert_eq!(colors.len(), 1);
    }
}
