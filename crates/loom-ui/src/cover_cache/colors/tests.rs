use rune::ImageCache;

use super::*;

#[path = "../../../tests/fixtures/cover_colors.rs"]
mod fixtures;

#[test]
fn rune_cover_colors_match_the_shared_fixtures() {
    let cache = ImageCache::new(Arc::new(|| {}));
    for fixture in fixtures::COVERS {
        let image = cache.load(fixture.bytes);
        assert_eq!(image.wait(), Ok(fixture.size), "{}", fixture.name);
        let channels: Vec<_> = extract_colors(&image)
            .iter()
            .flat_map(CoverColors::iter)
            .map(|rgba| [rgba.r, rgba.g, rgba.b])
            .collect();
        fixture.check(&channels);
    }
}

#[test]
fn equally_populated_buckets_have_a_stable_primary() {
    const RED: [u8; 4] = [224, 32, 32, 255];
    const BLUE: [u8; 4] = [32, 32, 224, 255];
    let one = dominant_colors(&[RED, BLUE].concat());
    let other = dominant_colors(&[BLUE, RED].concat());
    assert_eq!(one, other);
    assert!(one.is_some_and(|colors| colors.primary().b > colors.primary().r));
}

#[test]
fn nearby_shades_are_skipped_and_the_palette_is_capped() {
    const RED: [u8; 4] = [224, 32, 32, 255];
    const NEAR_RED: [u8; 4] = [208, 32, 32, 255];
    const BLUE: [u8; 4] = [32, 32, 224, 255];
    const GREEN: [u8; 4] = [32, 224, 32, 255];
    const WHITE: [u8; 4] = [255; 4];
    const BUCKETS: [([u8; 4], usize); 5] =
        [(RED, 5), (NEAR_RED, 4), (BLUE, 3), (GREEN, 2), (WHITE, 1)];

    let pixels: Vec<_> = BUCKETS
        .into_iter()
        .flat_map(|(pixel, count)| std::iter::repeat_n(pixel, count).flatten())
        .collect();
    let extracted = dominant_colors(&pixels);
    let picked: Vec<_> = extracted.iter().flat_map(CoverColors::iter).collect();
    assert_eq!(picked.len(), MOST_COLORS);
    assert!(matches!(picked.as_slice(), [red, blue, green]
        if red.r > red.b && blue.b > blue.r && green.g > green.r));
}

#[test]
fn a_vivid_color_goes_before_a_grey_that_is_somewhat_more_common() {
    const GREY: [u8; 4] = [120, 120, 120, 255];
    const RED: [u8; 4] = [224, 32, 32, 255];
    let pixels = [[GREY; 3].concat(), [RED; 2].concat()].concat();
    let Some(colors) = dominant_colors(&pixels) else {
        unreachable!("the pixels have colors");
    };
    assert!((colors.primary().r - colors.primary().g).abs() < 0.01);
    assert!(colors.tones()[0].r > colors.tones()[0].g);
    assert_eq!(colors.tones().len(), 2);
}
