use std::ops::RangeInclusive;

use loom_domain::AccentColor;

use super::active::{ActiveTheme, Appearance};
use super::color::{Rgba, TRANSPARENT};
use super::contrast::{WHITE, contrast, mix};
use super::hsl::Hsl;
use super::palette::{Palette, hex};

const READABLE: f32 = 4.55;
const LEAST_VIVID: f32 = 0.22;
const BROWN_HUES: RangeInclusive<f32> = 20.0..=70.0;
const RICH_SATURATION: f32 = 0.55;
const ACCENT_STEP: f32 = 0.01;
const ACCENT_STEPS: u8 = 60;
const DARK_ACCENT_LIGHTNESS: f32 = 0.6;
const LIGHT_ACCENT_LIGHTNESS: f32 = 0.45;
const DARK_ROW_SHARE: f32 = 0.15;
const LIGHT_ROW_SHARE: f32 = 0.12;
const PALE_LIGHTNESS: f32 = 0.72;
const PAGE_SHARE: f32 = 0.20;
const WASHED_SHARE: f32 = 0.10;
const GLOW_SHARES: [f32; GLOWS] = [0.42, 0.38];
const SHARE_STEPS: u8 = 40;
const LINE_VEIL: f32 = 0.12;
const DARK_CARD_SHARE: f32 = 0.04;
const LIGHT_CARD_SHARE: f32 = 0.5;
const ICON_SHARE: f32 = 0.05;
const DARK_MUTED: Rgba = hex(0xb4b4_bcff);
const LIGHT_MUTED: Rgba = hex(0x4c4c_53ff);
const LIGHT_DANGER: Rgba = hex(0x7f1d_1dff);
const GLOW_CENTERS: [[f32; 2]; GLOWS] = [[0.08, 0.0], [1.0, 0.30]];
const GLOW_REACH: [[f32; 2]; GLOWS] = [[0.56, 0.66], [0.44, 0.56]];
const CHECKED_ACROSS: u8 = 24;
const CHECKED_DOWN: u8 = 16;
const OPAQUE: f32 = 1.0;
const GLOWS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tint {
    Even,
    Glowing,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Glow {
    pub(super) color: Rgba,
    pub(super) share: f32,
    pub(super) center: [f32; 2],
    pub(super) reach: [f32; 2],
}

impl Glow {
    fn share_at(&self, across: f32, down: f32) -> f32 {
        let away = ((across - self.center[0]) / self.reach[0])
            .hypot((down - self.center[1]) / self.reach[1]);
        let near = (OPAQUE - away).max(0.0);
        self.share * near * near * (3.0 - 2.0 * near)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Wash {
    pub(super) ground: Rgba,
    pub(super) glows: [Glow; GLOWS],
}

impl Wash {
    pub(crate) const fn ground(&self) -> Rgba {
        self.ground
    }

    pub(crate) fn at(&self, across: f32, down: f32) -> Rgba {
        self.glows.iter().fold(self.ground, |under, glow| {
            mix(under, glow.color, glow.share_at(across, down))
        })
    }

    pub(crate) fn strongest_glow(&self, from: [f32; 2], to: [f32; 2]) -> f32 {
        let ground = self.ground;
        self.glows
            .iter()
            .map(|glow| {
                let [across, down] =
                    [0, 1].map(|axis| glow.center[axis].clamp(from[axis], to[axis]));
                let apart = [
                    glow.color.r - ground.r,
                    glow.color.g - ground.g,
                    glow.color.b - ground.b,
                ];
                apart.into_iter().map(f32::abs).fold(0.0, f32::max) * glow.share_at(across, down)
            })
            .sum()
    }

    fn dimmed(self, strength: f32) -> Self {
        Self {
            glows: self.glows.map(|glow| Glow {
                share: glow.share * strength,
                ..glow
            }),
            ..self
        }
    }

    fn all_readable(&self, palette: &Palette) -> bool {
        (0..=CHECKED_DOWN).all(|row| {
            (0..=CHECKED_ACROSS).all(|column| {
                let across = f32::from(column) / f32::from(CHECKED_ACROSS);
                let down = f32::from(row) / f32::from(CHECKED_DOWN);
                readable(self.at(across, down), palette)
            })
        })
    }
}

impl ActiveTheme {
    pub(crate) fn tinted(&self, tones: &[Rgba], tint: Tint) -> Self {
        let Some(&tone) = tones.first() else {
            return *self;
        };
        if self.palette.contrast.is_increased() {
            return *self;
        }
        let inked = inked(self);
        let most = match tint {
            Tint::Even => PAGE_SHARE,
            Tint::Glowing => WASHED_SHARE,
        };
        let page = Rgba {
            a: OPAQUE,
            ..self.palette.page_background
        };
        let tone = pale_enough(tone, self.appearance);
        let ground = shares(most)
            .map(|share| mix(page, tone, share))
            .find(|&ground| {
                readable(ground, &inked) && readable(card(ground, self.appearance), &inked)
            })
            .unwrap_or(page);
        Self {
            palette: Palette {
                page_background: Rgba {
                    a: self.palette.page_background.a,
                    ..ground
                },
                page_surface: TRANSPARENT,
                sidebar_background: TRANSPARENT,
                surface: Rgba {
                    a: self.palette.surface.a,
                    ..card(ground, self.appearance)
                },
                icon_surface: mix(ground, inked.text, ICON_SHARE),
                ..inked
            },
            ..*self
        }
    }

    pub(crate) fn wash(&self, tones: &[Rgba]) -> Option<Wash> {
        let first = *tones.first()?;
        if self.palette.contrast.is_increased() {
            return None;
        }
        let second = tones.get(1).copied().unwrap_or(first);
        let glow = |index: usize, tone| Glow {
            color: pale_enough(tone, self.appearance),
            share: GLOW_SHARES[index],
            center: GLOW_CENTERS[index],
            reach: GLOW_REACH[index],
        };
        let wash = Wash {
            ground: self.palette.page_background,
            glows: [glow(0, first), glow(1, second)],
        };
        shares(OPAQUE)
            .map(|strength| wash.dimmed(strength))
            .find(|wash| wash.all_readable(&self.palette))
    }

    pub(crate) fn with_cover_accent(&self, tones: &[Rgba]) -> Self {
        if self.accent != AccentColor::Theme || self.palette.contrast.is_increased() {
            return *self;
        }
        let Some((accent, row)) = accent(tones, self) else {
            return *self;
        };
        Self {
            palette: Palette {
                playing_accent: accent,
                positive_surface: row,
                ..self.palette
            },
            ..*self
        }
    }
}

fn shares(most: f32) -> impl Iterator<Item = f32> {
    (0..=SHARE_STEPS)
        .rev()
        .map(move |step| most * f32::from(step) / f32::from(SHARE_STEPS))
}

fn inked(theme: &ActiveTheme) -> Palette {
    let palette = theme.palette;
    let veil = |a: f32| Rgba { a, ..palette.text };
    let (muted, danger) = match theme.appearance {
        Appearance::Dark => (DARK_MUTED, palette.danger_text),
        Appearance::Light => (LIGHT_MUTED, LIGHT_DANGER),
    };
    Palette {
        danger_text: danger,
        muted_text: muted,
        muted_control: muted,
        border: veil(LINE_VEIL),
        ..palette.with_veiled_marks()
    }
}

fn card(ground: Rgba, appearance: Appearance) -> Rgba {
    let (toward, share) = match appearance {
        Appearance::Dark => (WHITE, DARK_CARD_SHARE),
        Appearance::Light => (WHITE, LIGHT_CARD_SHARE),
    };
    mix(ground, toward, share)
}

fn pale_enough(tone: Rgba, appearance: Appearance) -> Rgba {
    match appearance {
        Appearance::Dark => tone,
        Appearance::Light => {
            let color = Hsl::from(tone);
            Rgba::from(Hsl {
                lightness: color.lightness.max(PALE_LIGHTNESS),
                ..color
            })
        }
    }
}

pub(crate) fn vividness(color: Rgba) -> f32 {
    color.r.max(color.g).max(color.b) - color.r.min(color.g).min(color.b)
}

pub(crate) fn is_vivid(color: Rgba) -> bool {
    vividness(color) >= LEAST_VIVID
}

pub(crate) fn darkens_to_brown(color: Rgba) -> bool {
    is_vivid(color) && BROWN_HUES.contains(&Hsl::from(color).degrees())
}

fn accent(tones: &[Rgba], theme: &ActiveTheme) -> Option<(Rgba, Rgba)> {
    let vivid = tones
        .iter()
        .copied()
        .filter(|&tone| is_vivid(tone))
        .max_by(|one, other| vividness(*one).total_cmp(&vividness(*other)))?;
    let color = Hsl::from(vivid);
    let (start, step, share) = match theme.appearance {
        Appearance::Dark => (
            color.lightness.max(DARK_ACCENT_LIGHTNESS),
            ACCENT_STEP,
            DARK_ROW_SHARE,
        ),
        Appearance::Light => (
            color.lightness.min(LIGHT_ACCENT_LIGHTNESS),
            -ACCENT_STEP,
            LIGHT_ROW_SHARE,
        ),
    };
    let palette = &theme.palette;
    let page = Rgba {
        a: OPAQUE,
        ..palette.page_background
    };
    shares(share).find_map(|share| {
        (0..=ACCENT_STEPS)
            .map(|tried| {
                let accent = Rgba::from(Hsl {
                    saturation: color.saturation.max(RICH_SATURATION),
                    lightness: (start + step * f32::from(tried)).clamp(0.0, 1.0),
                    ..color
                });
                (accent, mix(page, accent, share))
            })
            .find(|&(accent, row)| {
                contrast(accent, page) >= READABLE
                    && [accent, palette.text, palette.muted_text]
                        .into_iter()
                        .all(|text| contrast(text, row) >= READABLE)
            })
    })
}

fn over(veil: Rgba, under: Rgba) -> Rgba {
    mix(under, Rgba { a: OPAQUE, ..veil }, veil.a)
}

fn readable(ground: Rgba, palette: &Palette) -> bool {
    [
        ground,
        over(palette.hover_background, ground),
        over(palette.selected_background, ground),
    ]
    .into_iter()
    .all(|under| {
        [palette.text, palette.muted_text, palette.danger_text]
            .into_iter()
            .all(|text| contrast(text, under) >= READABLE)
    })
}

#[cfg(test)]
mod tests;
