use loom_domain::{AccentColor, WindowMaterial};

use super::{
    Bitmap, CHANNELS, FACE_FOCUS, Framing, Look, PICTURE_HEIGHT, glow_parts, middle, name_room,
    prepare, wash_picture,
};
use crate::theme::{Beneath, Tint, Wash, hex, solid};
use crate::{ActiveTheme, Appearance, ContrastLevel, DARK, LIGHT, Palette, Rgba, contrast, mix};

const SIDE: u16 = 1200;
const WIDE: f32 = 1440.0;
const CENTER: f32 = 0.5;
const SMALL_TEXT: f32 = 4.5;
const TITLE: f32 = 3.0;
const PAGE_LEFT: f32 = 240.0;
const PANEL_RIGHT: f32 = 232.0;
const TITLE_BAR_TEXT: [f32; 2] = [16.0, 38.0];
const TITLE_TOP: f32 = 222.0;
const DETAILS_TOP: f32 = 288.0;
const HEADER_BOTTOM: f32 = 460.0;
const BIGGEST_STEP: f32 = 4.0;
const PACE_ROWS: usize = 8;
const BIGGEST_CHANGE: f32 = 4.0;
const FRAMING: Framing = Framing {
    width: WIDE,
    left: PAGE_LEFT,
    focus: CENTER,
    title_top: TITLE_TOP,
    name_left: None,
};
const THEMES: [(Appearance, Palette); 2] = [(Appearance::Light, LIGHT), (Appearance::Dark, DARK)];

fn look(appearance: Appearance, palette: &Palette) -> Look {
    Look {
        appearance,
        page: palette.surface,
        text: palette.text,
        small_text: palette.muted_text,
        glass: glass(appearance),
        control: theme(appearance).quiet_button_colors().base,
    }
}

fn theme(appearance: Appearance) -> ActiveTheme {
    ActiveTheme::new(
        appearance,
        WindowMaterial::Opaque,
        AccentColor::Theme,
        ContrastLevel::Standard,
    )
}

fn glass(appearance: Appearance) -> Rgba {
    theme(appearance)
        .chrome_glass(Beneath::ShadedPicture)
        .hardest_to_read_on()
}

fn cover(side: u16, color: impl Fn(u16, u16) -> [u8; 4]) -> Bitmap {
    Bitmap {
        width: side,
        height: side,
        rgba: (0..side)
            .flat_map(|y| (0..side).map(move |x| (x, y)))
            .flat_map(|(x, y)| color(x, y))
            .collect(),
    }
}

fn gray(level: u8) -> [u8; 4] {
    [level, level, level, u8::MAX]
}

fn prepared(cover: &Bitmap, look: &Look) -> Bitmap {
    let Some(picture) = prepare(cover, FRAMING, look) else {
        unreachable!("the cover has pixels");
    };
    picture
}

fn pixel(picture: &Bitmap, column: u16, row: u16) -> Rgba {
    let at = 4 * (usize::from(row) * usize::from(picture.width) + usize::from(column));
    let [r, g, b, a] =
        [0, 1, 2, 3].map(|channel| f32::from(picture.rgba[at + channel]) / f32::from(u8::MAX));
    Rgba { r, g, b, a }
}

fn rows(picture: &Bitmap, from: f32, to: f32) -> Vec<u16> {
    let point = |row: u16| (f32::from(row) + 0.5) * PICTURE_HEIGHT / f32::from(picture.height);
    (0..picture.height)
        .filter(|&row| (from..to).contains(&point(row)))
        .collect()
}

fn lowest_contrast(picture: &Bitmap, text: Rgba, from: f32, to: f32) -> f32 {
    rows(picture, from, to)
        .into_iter()
        .flat_map(|y| (0..picture.width).step_by(7).map(move |x| (x, y)))
        .map(|(x, y)| contrast(text, pixel(picture, x, y)))
        .fold(f32::INFINITY, f32::min)
}

fn bytes(color: Rgba) -> [f32; 3] {
    [color.r, color.g, color.b].map(|channel| (channel * f32::from(u8::MAX)).round())
}

#[test]
fn a_white_and_a_black_cover_leave_the_title_and_the_details_readable() {
    for (appearance, palette) in THEMES {
        for level in [u8::MIN, u8::MAX] {
            let picture = prepared(
                &cover(SIDE, |_, _| gray(level)),
                &look(appearance, &palette),
            );
            let title = lowest_contrast(&picture, palette.text, TITLE_TOP, HEADER_BOTTOM);
            assert!(title >= TITLE, "{appearance:?} {level}: title {title}");
            let details =
                lowest_contrast(&picture, palette.muted_text, DETAILS_TOP, PICTURE_HEIGHT);
            assert!(
                details >= SMALL_TEXT,
                "{appearance:?} {level}: details {details}"
            );
        }
    }
}

#[test]
fn the_text_of_the_title_bar_and_of_the_sidebar_reads_over_any_cover() {
    const COVERS: [[u8; 4]; 6] = [
        [0, 0, 0, 255],
        [255, 255, 255, 255],
        [255, 0, 0, 255],
        [255, 230, 0, 255],
        [0, 32, 255, 255],
        [0, 255, 120, 255],
    ];
    for (appearance, palette) in THEMES {
        let glass = glass(appearance);
        for color in COVERS {
            let picture = prepared(&cover(SIDE, |_, _| color), &look(appearance, &palette));
            let title =
                lowest_contrast(&picture, palette.text, TITLE_BAR_TEXT[0], TITLE_BAR_TEXT[1]);
            assert!(title >= SMALL_TEXT, "{appearance:?} {color:?}: {title}");
            let points = WIDE / f32::from(picture.width);
            let sidebar = (0..picture.height)
                .flat_map(|y| (0..picture.width).step_by(7).map(move |x| (x, y)))
                .filter(|&(x, _)| f32::from(x) * points < PANEL_RIGHT)
                .map(|(x, y)| mix(pixel(&picture, x, y), solid(glass), glass.a))
                .map(|shown| contrast(palette.muted_text, shown))
                .fold(f32::INFINITY, f32::min);
            assert!(sidebar >= SMALL_TEXT, "{appearance:?} {color:?}: {sidebar}");
        }
    }
}

#[test]
fn a_bright_corner_is_enough_to_shade_the_text_more() {
    let palette = DARK;
    let corner = cover(SIDE, |x, _| {
        gray(if x > SIDE / 4 * 3 { u8::MAX } else { u8::MIN })
    });
    let picture = prepared(&corner, &look(Appearance::Dark, &palette));
    let details = lowest_contrast(&picture, palette.muted_text, DETAILS_TOP, PICTURE_HEIGHT);
    assert!(details >= SMALL_TEXT, "{details}");
}

#[test]
fn a_cover_that_already_lets_the_text_read_keeps_the_shade_of_the_design() {
    let palette = DARK;
    let look = look(Appearance::Dark, &palette);
    let picture = prepared(&cover(SIDE, |_, _| gray(70)), &look);
    let row = picture.height / 2;
    let shown = pixel(&picture, picture.width - 1, row);
    let share = 0.16 + (0.66 - 0.16) * (0.5 - 0.30) / (0.56 - 0.30);
    let expected = 70.0 / 255.0 + (palette.surface.r - 70.0 / 255.0) * share;
    assert!((shown.r - expected).abs() < 0.01, "{} {expected}", shown.r);
}

#[test]
fn the_picture_ends_exactly_in_the_color_of_the_page() {
    for (appearance, palette) in THEMES {
        for level in [u8::MIN, u8::MAX] {
            let picture = prepared(
                &cover(SIDE, |_, _| gray(level)),
                &look(appearance, &palette),
            );
            for x in 0..picture.width {
                let last = pixel(&picture, x, picture.height - 1);
                assert_eq!(
                    bytes(last),
                    bytes(palette.surface),
                    "{appearance:?} {level}"
                );
                assert!(last.a >= 1.0);
            }
        }
    }
}

#[test]
fn a_page_that_lets_the_window_through_gets_a_picture_that_vanishes() {
    let palette = DARK;
    let mut look = look(Appearance::Dark, &palette);
    look.page.a = 0.28;
    let picture = prepared(&cover(SIDE, |_, _| gray(u8::MAX)), &look);
    let alphas: Vec<f32> = (0..picture.height)
        .map(|y| pixel(&picture, 0, y).a)
        .collect();
    assert!(alphas.is_sorted_by(|above, below| above >= below));
    assert_eq!(alphas.first(), Some(&1.0));
    assert_eq!(alphas.last(), Some(&0.0));
}

#[test]
fn the_shade_grows_without_steps() {
    for (appearance, palette) in THEMES {
        for level in [u8::MIN, u8::MAX] {
            let picture = prepared(
                &cover(SIDE, |_, _| gray(level)),
                &look(appearance, &palette),
            );
            let averages: Vec<f32> = (0..picture.height)
                .map(|y| {
                    (0..picture.width)
                        .map(|x| pixel(&picture, x, y).g * f32::from(u8::MAX))
                        .sum::<f32>()
                        / f32::from(picture.width)
                })
                .collect();
            for pair in averages.windows(2) {
                let step = (pair[1] - pair[0]).abs();
                assert!(step <= BIGGEST_STEP, "{appearance:?} {level}: {step}");
            }
        }
    }
}

#[test]
fn neighbouring_pixels_break_the_bands_of_a_long_fade() {
    let picture = prepared(
        &cover(SIDE, |_, _| gray(90)),
        &look(Appearance::Dark, &DARK),
    );
    let mixed = rows(&picture, 0.0, PICTURE_HEIGHT / 2.0)
        .into_iter()
        .filter(|&y| {
            let first = pixel(&picture, picture.width - 1, y);
            (picture.width - 40..picture.width).any(|x| pixel(&picture, x, y) != first)
        })
        .count();
    assert!(mixed > usize::from(picture.height) / 4, "{mixed}");
}

#[test]
fn the_cover_is_cropped_to_the_shape_of_the_page_and_never_squeezed() {
    let look = look(Appearance::Dark, &DARK);
    for (width, focus, first_row) in [
        (1200.0, 0.5, 274.0),
        (1200.0, 0.55, 301.0),
        (600.0, 0.5, 0.0),
    ] {
        let ramp = cover(SIDE, |_, y| {
            gray(u8::try_from(u32::from(y) * 160 / u32::from(SIDE)).unwrap_or(u8::MAX))
        });
        let Some(picture) = prepare(
            &ramp,
            Framing {
                width,
                left: PAGE_LEFT,
                focus,
                title_top: TITLE_TOP,
                name_left: None,
            },
            &look,
        ) else {
            unreachable!("the cover has pixels");
        };
        let shape = f32::from(picture.width) / f32::from(picture.height);
        assert!((shape - width / PICTURE_HEIGHT).abs() < 0.01, "{shape}");
        let level = first_row / f32::from(SIDE) * 160.0 / 255.0;
        let shown = pixel(&picture, picture.width - 1, 0).r;
        let expected = level + (DARK.surface.r - level) * 0.10;
        assert!((shown - expected).abs() < 0.01, "{shown} {expected}");
    }
}

#[test]
fn a_tiny_cover_still_gets_a_smooth_picture() {
    let look = look(Appearance::Dark, &DARK);
    let picture = prepared(&cover(1, |_, _| gray(u8::MAX)), &look);
    assert!(picture.height >= 300, "{}", picture.height);
    assert_eq!(
        bytes(pixel(&picture, 0, picture.height - 1)),
        bytes(DARK.surface)
    );
}

#[test]
fn the_see_through_parts_of_a_cover_show_the_page() {
    let look = look(Appearance::Light, &LIGHT);
    let picture = prepared(&cover(SIDE, |_, _| [0, 0, 0, 0]), &look);
    assert_eq!(bytes(pixel(&picture, 0, 0)), bytes(LIGHT.surface));
}

#[test]
fn a_cover_without_pixels_or_a_page_without_width_has_no_picture() {
    let look = look(Appearance::Dark, &DARK);
    let empty = Bitmap {
        width: 0,
        height: 0,
        rgba: Vec::new(),
    };
    assert_eq!(prepare(&empty, FRAMING, &look), None);
    let short = Bitmap {
        width: 2,
        height: 2,
        rgba: vec![0; 4],
    };
    assert_eq!(prepare(&short, FRAMING, &look), None);
    for width in [0.0, -1.0, f32::NAN, f32::INFINITY] {
        let framing = Framing {
            width,
            left: PAGE_LEFT,
            focus: CENTER,
            title_top: TITLE_TOP,
            name_left: None,
        };
        assert_eq!(prepare(&cover(4, |_, _| gray(9)), framing, &look), None);
    }
}

#[test]
fn the_shade_never_changes_pace_abruptly() {
    for (appearance, palette) in THEMES {
        for level in [u8::MIN, u8::MAX] {
            let picture = prepared(
                &cover(SIDE, |_, _| gray(level)),
                &look(appearance, &palette),
            );
            let averages: Vec<f32> = (0..picture.height)
                .map(|row| {
                    (0..picture.width)
                        .map(|column| pixel(&picture, column, row).g * f32::from(u8::MAX))
                        .sum::<f32>()
                        / f32::from(picture.width)
                })
                .collect();
            for around in averages.windows(PACE_ROWS * 2 + 1) {
                let before = around[PACE_ROWS] - around[0];
                let after = around[PACE_ROWS * 2] - around[PACE_ROWS];
                let change = (after - before).abs();
                assert!(change <= BIGGEST_CHANGE, "{appearance:?} {level}: {change}");
            }
        }
    }
}

#[test]
fn the_glows_keep_their_colors_without_steps_between_neighbours() {
    let theme = ActiveTheme::new(
        Appearance::Dark,
        WindowMaterial::Opaque,
        AccentColor::Theme,
        ContrastLevel::Standard,
    );
    let tones = [hex(0xd946_56ff), hex(0x1e4f_d8ff)];
    let Some(wash) = theme.tinted(&tones, Tint::Glowing).wash(&tones) else {
        unreachable!("a cover with colors has glows");
    };
    let picture = wash_picture(&wash);
    let row = usize::from(picture.width) * CHANNELS;
    assert_eq!(picture.rgba.len(), row * usize::from(picture.height));
    for (y, line) in (0..picture.height).zip(picture.rgba.chunks_exact(row)) {
        for (x, pixel) in (0..picture.width).zip(line.as_chunks::<CHANNELS>().0) {
            let expected = bytes(wash.at(middle(x, picture.width), middle(y, picture.height)));
            for (byte, level) in pixel.iter().zip(expected) {
                assert!((f32::from(*byte) - level).abs() <= 1.0);
            }
            assert_eq!(pixel[CHANNELS - 1], u8::MAX);
        }
    }
}

fn glows(material: WindowMaterial) -> Wash {
    let theme = ActiveTheme::new(
        Appearance::Dark,
        material,
        AccentColor::Theme,
        ContrastLevel::Standard,
    );
    let tones = [hex(0xd946_56ff), hex(0x1e4f_d8ff)];
    let Some(wash) = theme.tinted(&tones, Tint::Glowing).wash(&tones) else {
        unreachable!("a cover with colors has glows");
    };
    wash
}

#[test]
fn the_window_paints_glows_only_where_they_can_be_seen() {
    const MOST_OF_THE_WINDOW: f32 = 0.7;
    const LEAST_VISIBLE: f32 = 0.5;
    let wash = glows(WindowMaterial::Opaque);
    let whole = wash_picture(&wash);
    let levels = |color: Rgba| [color.r, color.g, color.b].map(|channel| channel * 255.0);
    let ground = levels(wash.ground());
    let parts = glow_parts(&wash);
    let mut painted = vec![false; usize::from(whole.width) * usize::from(whole.height)];
    let row = usize::from(whole.width);
    let texel = |share: f32, length: u16| {
        (0..=length)
            .find(|&index| f32::from(index) / f32::from(length) >= share)
            .map_or(0, usize::from)
    };
    for part in &parts {
        let [left, top] = [
            texel(part.from[0], whole.width),
            texel(part.from[1], whole.height),
        ];
        let width = usize::from(part.picture.width);
        for (y, line) in part.picture.rgba.chunks_exact(width * CHANNELS).enumerate() {
            let start = (top + y) * row + left;
            assert_eq!(
                line,
                &whole.rgba[start * CHANNELS..(start + width) * CHANNELS]
            );
            assert!(!painted[start..start + width].contains(&true));
            painted[start..start + width].fill(true);
        }
    }
    let share = parts
        .iter()
        .map(|part| (part.to[0] - part.from[0]) * (part.to[1] - part.from[1]));
    assert!(share.sum::<f32>() < MOST_OF_THE_WINDOW);
    for y in 0..whole.height {
        for x in 0..whole.width {
            if painted[usize::from(y) * row + usize::from(x)] {
                continue;
            }
            let color = levels(wash.at(middle(x, whole.width), middle(y, whole.height)));
            for (level, under) in color.into_iter().zip(ground) {
                assert!((level - under).abs() <= LEAST_VISIBLE);
            }
        }
    }
}

#[test]
fn a_window_that_lets_the_desktop_through_gets_its_glows_in_one_piece() {
    let parts = glow_parts(&glows(WindowMaterial::Glass));
    assert_eq!(parts.len(), 1);
}

const NAME_LEFT: f32 = PAGE_LEFT + 28.0;
const WINDOWS: [f32; 4] = [900.0, 1280.0, WIDE, 2560.0];
const NARROWEST_NAME: f32 = 215.0;

fn photo(width: u16, height: u16, color: impl Fn(u16, u16) -> [u8; 4]) -> Bitmap {
    Bitmap {
        width,
        height,
        rgba: (0..height)
            .flat_map(|y| (0..width).map(move |x| (x, y)))
            .flat_map(|(x, y)| color(x, y))
            .collect(),
    }
}

fn beside(width: f32) -> Framing {
    Framing {
        width,
        name_left: Some(NAME_LEFT),
        ..FRAMING
    }
}

#[test]
fn a_tall_photo_leaves_the_name_beside_the_face() {
    const FACE: [f32; 4] = [0.32, 0.68, 0.10, 0.45];
    let palette = DARK;
    let look = look(Appearance::Dark, &palette);
    for (across, down) in [(800, 1200), (800, 1000), (600, 1200), (905, 1000)] {
        let portrait = photo(across, down, |x, y| {
            let at = [
                f32::from(x) / f32::from(across),
                f32::from(y) / f32::from(down),
            ];
            let face = (FACE[0]..FACE[1]).contains(&at[0]) && (FACE[2]..FACE[3]).contains(&at[1]);
            if face {
                [255, 0, 0, 255]
            } else {
                [0, 0, 60, 255]
            }
        });
        for width in WINDOWS {
            let framing = beside(width);
            let room = name_room([across, down].map(u32::from), framing);
            let Some(picture) = prepare(&portrait, framing, &look) else {
                unreachable!("the photo has pixels");
            };
            let points = width / f32::from(picture.width);
            let red = |x: u16, y: u16| {
                let shown = pixel(&picture, x, y);
                shown.r > shown.b + 0.05
            };
            let first = (0..picture.width)
                .find(|&x| (0..picture.height).step_by(5).any(|y| red(x, y)))
                .map(|x| f32::from(x) * points);
            let Some(first) = first else {
                unreachable!("{across}x{down} at {width}: the face is in the picture");
            };
            assert!(
                first >= NAME_LEFT + room,
                "{across}x{down} {width}: {first} {room}"
            );
            assert!(room >= NARROWEST_NAME, "{across}x{down} {width}: {room}");
            let top = (0..picture.height)
                .find(|&y| (0..picture.width).any(|x| red(x, y)))
                .map(|y| f32::from(y) * PICTURE_HEIGHT / f32::from(picture.height));
            assert!(
                top.is_some_and(|top| top > 20.0),
                "the head is whole: {top:?}"
            );
        }
    }
}

#[test]
fn a_tall_photo_melts_into_the_page_without_a_step() {
    let palette = DARK;
    let look = look(Appearance::Dark, &palette);
    let white = photo(800, 1200, |_, _| gray(u8::MAX));
    let Some(picture) = prepare(&white, beside(WIDE), &look) else {
        unreachable!("the photo has pixels");
    };
    let row = picture.height / 4;
    assert_eq!(bytes(pixel(&picture, 0, row)), bytes(palette.surface));
    let steps = (1..picture.width).map(|x| {
        let [before, after] = [x - 1, x].map(|x| pixel(&picture, x, row).g * f32::from(u8::MAX));
        (after - before).abs()
    });
    let biggest = steps.fold(0.0, f32::max);
    assert!(biggest <= BIGGEST_STEP, "{biggest}");
}

#[test]
fn a_square_or_a_wide_photo_still_fills_the_window() {
    let look = look(Appearance::Dark, &DARK);
    for (across, down) in [(1000, 1000), (1500, 1000)] {
        let framing = beside(WIDE);
        assert!(name_room([across, down].map(u32::from), framing) >= WIDE - NAME_LEFT);
        let photo = photo(across, down, |_, _| gray(200));
        assert_eq!(
            prepare(&photo, framing, &look),
            prepare(
                &photo,
                Framing {
                    name_left: None,
                    ..framing
                },
                &look
            )
        );
    }
}

#[test]
fn a_square_photo_shows_the_whole_face_above_the_details() {
    const FACE_ROWS: [f32; 2] = [0.12, 0.40];
    let look = look(Appearance::Dark, &DARK);
    let portrait = photo(1000, 1000, |_, y| {
        if (FACE_ROWS[0]..FACE_ROWS[1]).contains(&(f32::from(y) / 1000.0)) {
            [255, 0, 0, 255]
        } else {
            [0, 0, 60, 255]
        }
    });
    let framing = Framing {
        focus: FACE_FOCUS,
        ..beside(WIDE)
    };
    let Some(picture) = prepare(&portrait, framing, &look) else {
        unreachable!("the photo has pixels");
    };
    let face: Vec<u16> = (0..picture.height)
        .filter(|&y| {
            let shown = pixel(&picture, picture.width / 2, y);
            shown.r > shown.b + 0.05
        })
        .collect();
    assert!(face.first().is_some_and(|&top| top > 0), "{face:?}");
}
