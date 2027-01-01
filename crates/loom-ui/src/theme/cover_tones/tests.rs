use loom_domain::{AccentColor, Hue, WindowMaterial};

use super::*;
use crate::theme::contrast_theme::samples::aquatic;
use crate::theme::{ContrastLevel, hue_color};

const SMALL_TEXT: f32 = 4.5;
const BLACK: Rgba = hex(0x0000_00ff);
const GREY: Rgba = hex(0x8080_80ff);
const YELLOW: Rgba = hex(0xffff_00ff);
const RED: Rgba = hex(0xff00_00ff);
const ORANGE: Rgba = hex(0xf360_2cff);
const NAVY: Rgba = hex(0x0a10_60ff);
const APPEARANCES: [Appearance; 2] = [Appearance::Light, Appearance::Dark];

fn theme(appearance: Appearance, contrast: ContrastLevel) -> ActiveTheme {
    ActiveTheme::new(
        appearance,
        WindowMaterial::Opaque,
        AccentColor::Theme,
        contrast,
    )
}

fn plain(appearance: Appearance) -> ActiveTheme {
    theme(appearance, ContrastLevel::Standard)
}

fn covers() -> Vec<[Rgba; 2]> {
    let extremes = [WHITE, BLACK, GREY, YELLOW, RED, ORANGE, NAVY];
    let hues = Hue::ALL.map(hue_color);
    extremes
        .into_iter()
        .chain(hues)
        .flat_map(|first| [[first, first], [first, WHITE], [first, YELLOW]])
        .collect()
}

fn over(veil: Rgba, under: Rgba) -> Rgba {
    mix(under, Rgba { a: 1.0, ..veil }, veil.a)
}

fn assert_text_reads(palette: &Palette, ground: Rgba, what: &str) {
    for under in [
        ground,
        over(palette.hover_background, ground),
        over(palette.selected_background, ground),
    ] {
        for text in [palette.text, palette.muted_text, palette.danger_text] {
            let measured = contrast(text, under);
            assert!(measured >= SMALL_TEXT, "{what}: {measured} on {under:?}");
        }
    }
}

#[test]
fn text_reads_over_a_window_tinted_by_any_cover() {
    for appearance in APPEARANCES {
        for tones in covers() {
            for tint in [Tint::Even, Tint::Glowing] {
                let palette = plain(appearance).tinted(&tones, tint).palette;
                let what = format!("{appearance:?} {tones:?} {tint:?}");
                assert_text_reads(&palette, palette.page_background, &what);
                assert_text_reads(&palette, palette.surface, &what);
            }
        }
    }
}

#[test]
fn text_reads_over_every_part_of_the_wash() {
    for appearance in APPEARANCES {
        for tones in covers() {
            let theme = plain(appearance).tinted(&tones, Tint::Glowing);
            let Some(wash) = theme.wash(&tones) else {
                unreachable!("a cover with colors has a wash");
            };
            for row in 0..=30_u8 {
                for column in 0..=30_u8 {
                    let place = wash.at(f32::from(column) / 30.0, f32::from(row) / 30.0);
                    assert_text_reads(&theme.palette, place, &format!("{appearance:?} {tones:?}"));
                }
            }
        }
    }
}

#[test]
fn a_colorful_cover_can_be_noticed() {
    for appearance in APPEARANCES {
        for tone in [RED, ORANGE, hue_color(Hue::Blue), hue_color(Hue::Purple)] {
            let before = plain(appearance);
            let after = before
                .tinted(&[tone, tone], Tint::Even)
                .palette
                .page_background;
            let [most, least] = [
                after.r.max(after.g).max(after.b),
                after.r.min(after.g).min(after.b),
            ];
            assert!(most - least > 0.04, "{appearance:?} {tone:?} {after:?}");
            let washed = before.tinted(&[tone, tone], Tint::Glowing);
            let Some(wash) = washed.wash(&[tone, tone]) else {
                unreachable!("a cover with colors has a wash");
            };
            assert_ne!(wash.at(0.08, 0.0), wash.at(0.5, 1.0));
        }
    }
}

#[test]
fn the_accent_of_a_cover_reads_on_the_page_and_on_the_playing_row() {
    for appearance in APPEARANCES {
        for tone in [RED, ORANGE, YELLOW, NAVY]
            .into_iter()
            .chain(Hue::ALL.map(hue_color))
        {
            for tint in [Tint::Even, Tint::Glowing] {
                let tones = [tone, tone];
                let page = plain(appearance)
                    .tinted(&tones, tint)
                    .with_cover_accent(&tones);
                let palette = page.palette;
                assert_ne!(
                    palette.playing_accent,
                    plain(appearance).palette.playing_accent,
                    "{appearance:?} {tone:?} {tint:?}"
                );
                for ground in [palette.page_background, palette.positive_surface] {
                    let measured = contrast(palette.playing_accent, ground);
                    assert!(measured >= SMALL_TEXT, "{appearance:?} {tone:?} {measured}");
                }
                for text in [palette.text, palette.muted_text] {
                    let measured = contrast(text, palette.positive_surface);
                    assert!(measured >= SMALL_TEXT, "{appearance:?} {tone:?} {measured}");
                }
            }
        }
    }
}

#[test]
fn a_grey_cover_keeps_the_green() {
    for appearance in APPEARANCES {
        for tone in [WHITE, BLACK, GREY] {
            let theme = plain(appearance);
            let page = theme.with_cover_accent(&[tone]);
            assert_eq!(page.palette.playing_accent, theme.palette.playing_accent);
        }
    }
}

#[test]
fn a_chosen_accent_wins_over_the_cover() {
    let chosen = ActiveTheme::new(
        Appearance::Dark,
        WindowMaterial::Opaque,
        AccentColor::Swatch(Hue::Blue),
        ContrastLevel::Standard,
    );
    let page = chosen
        .tinted(&[ORANGE], Tint::Even)
        .with_cover_accent(&[ORANGE]);
    assert_eq!(page.palette.playing_accent, hue_color(Hue::Blue));
}

#[test]
fn more_contrast_keeps_solid_backgrounds_and_lines() {
    for contrast in [
        ContrastLevel::Increased,
        ContrastLevel::Theme(aquatic().into()),
    ] {
        let before = theme(Appearance::Dark, contrast);
        assert_eq!(before.tinted(&[ORANGE], Tint::Even), before);
        assert_eq!(before.with_cover_accent(&[ORANGE]), before);
        assert_eq!(before.wash(&[ORANGE]), None);
        assert_eq!(before.palette.chrome_line, before.palette.border);
    }
}

#[test]
fn a_cover_without_colors_leaves_the_theme_alone() {
    let before = plain(Appearance::Light);
    assert_eq!(before.tinted(&[], Tint::Glowing), before);
    assert_eq!(before.wash(&[]), None);
}

#[test]
fn a_see_through_window_stays_see_through() {
    let before = ActiveTheme::new(
        Appearance::Dark,
        WindowMaterial::Blurred,
        AccentColor::Theme,
        ContrastLevel::Standard,
    );
    let after = before.tinted(&[ORANGE], Tint::Even).palette;
    assert!((after.page_background.a - before.palette.page_background.a).abs() < f32::EPSILON);
    assert!((after.surface.a - before.palette.surface.a).abs() < f32::EPSILON);
    assert_ne!(after.page_background, before.palette.page_background);
}
