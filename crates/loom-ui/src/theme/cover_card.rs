use loom_domain::AccentColor;

use super::active::{ActiveTheme, Appearance};
use super::color::Rgba;
use super::contrast::{WHITE, contrast, darken};
use super::cover_tones::{Glow, Wash};
use super::palette::{DARK, Palette, hex};

const READABLE: f32 = 4.55;
const DARKEN_STEPS: u8 = 40;
const INK_ON_WHITE: Rgba = hex(0x0d0d_0fff);
const NEAR_CENTER: [f32; 2] = [0.0, 0.0];
const NEAR_REACH: [f32; 2] = [0.68, 0.92];
const FAR_CENTER: [f32; 2] = [1.0, 0.1];
const FAR_REACH: [f32; 2] = [0.72, 1.05];
const WHOLE: f32 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CoverCard {
    pub theme: ActiveTheme,
    pub wash: Wash,
}

impl ActiveTheme {
    pub(crate) fn cover_card(&self, tones: &[Rgba]) -> Option<CoverCard> {
        let first = *tones.first()?;
        if self.palette.contrast.is_increased() {
            return None;
        }
        let tone = |index: usize| under_white(tones.get(index).copied().unwrap_or(first));
        let glow = |index, center, reach| Glow {
            color: tone(index),
            share: WHOLE,
            center,
            reach,
        };
        Some(CoverCard {
            theme: Self {
                appearance: Appearance::Dark,
                accent: AccentColor::Theme,
                palette: Palette {
                    text: WHITE,
                    muted_text: WHITE,
                    accent: WHITE,
                    on_accent: INK_ON_WHITE,
                    icon_surface: tone(0),
                    ..DARK
                },
                ..*self
            },
            wash: Wash {
                ground: tone(0),
                glows: [
                    glow(1, NEAR_CENTER, NEAR_REACH),
                    glow(2, FAR_CENTER, FAR_REACH),
                ],
            },
        })
    }
}

fn under_white(tone: Rgba) -> Rgba {
    (0..=DARKEN_STEPS)
        .map(|step| darken(tone, f32::from(step) / f32::from(DARKEN_STEPS)))
        .find(|&color| contrast(WHITE, color) >= READABLE)
        .unwrap_or(DARK.page_background)
}

#[cfg(test)]
mod tests;
