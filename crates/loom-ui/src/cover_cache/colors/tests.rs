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
    assert!(colors.tones().all[0].r > colors.tones().all[0].g);
    assert_eq!(colors.tones().all.len(), 2);
}

const ORANGE: [u8; 4] = [236, 152, 84, 255];
const CORAL: [u8; 4] = [233, 87, 72, 255];
const SKY: [u8; 4] = [64, 140, 220, 255];
const GREY: [u8; 4] = [120, 120, 120, 255];

fn tones(parts: &[([u8; 4], usize)]) -> CoverTones {
    let pixels: Vec<u8> = parts
        .iter()
        .flat_map(|&(pixel, count)| std::iter::repeat_n(pixel, count).flatten())
        .collect();
    let Some(colors) = dominant_colors(&pixels) else {
        unreachable!("the pixels have colors");
    };
    colors.tones()
}

fn is_near(found: Option<Rgba>, [r, g, b, _]: [u8; 4]) -> bool {
    let wanted = Rgba {
        r: f32::from(r) / 255.0,
        g: f32::from(g) / 255.0,
        b: f32::from(b) / 255.0,
        a: 1.0,
    };
    found.is_some_and(|found| distance(found, wanted) < 0.01)
}

#[test]
fn a_dark_page_takes_the_next_color_instead_of_turning_brown() {
    let tones = tones(&[(ORANGE, 10), (CORAL, 5)]);

    assert!(is_near(tones.all.first().copied(), ORANGE));
    assert!(is_near(tones.page(Appearance::Dark), CORAL));
    assert!(is_near(tones.page(Appearance::Light), ORANGE));
}

#[test]
fn a_color_that_is_barely_there_never_takes_the_page() {
    let tones = tones(&[(ORANGE, 20), (SKY, 2)]);

    assert!(is_near(tones.page(Appearance::Dark), ORANGE));
}

#[test]
fn the_shades_of_an_orange_count_together_against_a_flat_color() {
    const SHADES: [[u8; 4]; 4] = [
        [236, 152, 84, 255],
        [220, 136, 68, 255],
        [236, 136, 84, 255],
        [220, 152, 68, 255],
    ];
    let parts: Vec<_> = SHADES
        .into_iter()
        .map(|shade| (shade, 5))
        .chain([(SKY, 4)])
        .collect();

    assert!(!is_near(tones(&parts).page(Appearance::Dark), SKY));
}

#[test]
fn an_orange_cover_without_another_vivid_color_stays_orange() {
    for parts in [&[(ORANGE, 10)][..], &[(ORANGE, 10), (GREY, 30)]] {
        assert!(is_near(tones(parts).page(Appearance::Dark), ORANGE));
    }
}

#[test]
fn a_cover_that_is_not_orange_keeps_its_first_color() {
    for first in [CORAL, SKY] {
        let tones = tones(&[(first, 10), (ORANGE, 8)]);
        assert!(is_near(tones.page(Appearance::Dark), first));
    }
}
