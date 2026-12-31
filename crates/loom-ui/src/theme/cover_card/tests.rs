use loom_domain::{AccentColor, Hue, WindowMaterial};

use super::*;
use crate::theme::active::Appearance;
use crate::theme::contrast::{WHITE, contrast, mix};
use crate::theme::cover_tones::vividness;
use crate::theme::palette::hex;
use crate::theme::{ContrastLevel, hue_color};

const SMALL_TEXT: f32 = 4.5;
const ICONS: f32 = 3.0;
const STEPS: u8 = 12;
const COVERS: [Rgba; 7] = [
    WHITE,
    hex(0x0000_00ff),
    hex(0x8080_80ff),
    hex(0xffff_00ff),
    hex(0xff00_00ff),
    hex(0xf360_2cff),
    hex(0x0a10_60ff),
];

fn theme(appearance: Appearance, contrast: ContrastLevel) -> ActiveTheme {
    ActiveTheme::new(
        appearance,
        WindowMaterial::Opaque,
        AccentColor::Swatch(Hue::Purple),
        contrast,
    )
}

fn places() -> impl Iterator<Item = [f32; 2]> {
    (0..=STEPS).flat_map(|down| {
        (0..=STEPS).map(move |across| [across, down].map(|at| f32::from(at) / f32::from(STEPS)))
    })
}

#[test]
fn everything_on_the_card_reads_over_the_colors_of_any_cover() {
    let tones: Vec<Rgba> = COVERS.into_iter().chain(Hue::ALL.map(hue_color)).collect();
    for appearance in [Appearance::Light, Appearance::Dark] {
        let plain = theme(appearance, ContrastLevel::Standard);
        for window in tones.windows(3) {
            for tones in [window, &window[..2], &window[..1]] {
                let Some(card) = plain.cover_card(tones) else {
                    unreachable!("a cover with colors gives a card");
                };
                let quiet = card.theme.quiet_button_colors();
                for [across, down] in places() {
                    let ground = card.wash.at(across, down);
                    for text in [card.theme.palette.text, card.theme.palette.muted_text] {
                        let measured = contrast(text, ground);
                        assert!(measured >= SMALL_TEXT, "{measured} {tones:?} {ground:?}");
                    }
                    let button = mix(
                        ground,
                        Rgba {
                            a: 1.0,
                            ..quiet.base
                        },
                        quiet.base.a,
                    );
                    assert!(contrast(quiet.label, button) >= ICONS, "{button:?}");
                }
                let play = card.theme.button_colors();
                assert!(contrast(play.label, play.base) >= SMALL_TEXT);
            }
        }
    }
}

#[test]
fn the_card_keeps_the_three_colors_of_a_vivid_cover() {
    let plain = theme(Appearance::Dark, ContrastLevel::Standard);
    let tones = [hex(0xc428_1cff), hex(0xf0a5_14ff), hex(0x1f62_aeff)];
    let Some(card) = plain.cover_card(&tones) else {
        unreachable!("a cover with colors gives a card");
    };
    let [near, far, ground] =
        [[0.0, 0.0], [1.0, 0.1], [0.45, 1.0]].map(|[x, y]| card.wash.at(x, y));
    for color in [near, far, ground] {
        assert!(vividness(color) > 0.3, "{color:?}");
    }
    assert!(near.r > near.b && near.g > ground.g);
    assert!(far.b > far.r);
    assert!(ground.r > ground.b);
}

#[test]
fn increased_contrast_and_a_cover_without_colors_give_no_card() {
    let tones = [hex(0xc428_1cff)];
    let increased = theme(Appearance::Dark, ContrastLevel::Increased);
    assert_eq!(increased.cover_card(&tones), None);
    let plain = theme(Appearance::Dark, ContrastLevel::Standard);
    assert_eq!(plain.cover_card(&[]), None);
}
