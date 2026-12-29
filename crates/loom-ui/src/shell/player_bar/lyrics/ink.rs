use loom_domain::LyricLine;
use rune::{Color, El, TextStyle, el, text};

use crate::Palette;
use crate::theme::{Rgba, mix};

pub(in crate::shell) const CURRENT_MARK_KEY: &str = "lyrics-current-mark";
const INSTRUMENTAL_MARK: &str = "♪";
const MARK_WIDTH: f32 = 3.0;
const MARK_RADIUS: f32 = 1.5;
pub(super) const CURRENT_OPACITY: f32 = 1.0;
pub(super) const UNSUNG_OPACITY: f32 = 0.45;
pub(super) const NEAR_OPACITY: f32 = 0.2;
const FAR_OPACITY: f32 = 0.14;
const DISTANT_OPACITY: f32 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum LyricsInk {
    Faded(Rgba),
    Solid { sung: Rgba, unsung: Rgba },
}

impl LyricsInk {
    pub(super) const fn new(palette: &Palette) -> Self {
        if palette.contrast.is_increased() {
            Self::Solid {
                sung: palette.text,
                unsung: palette.muted_text,
            }
        } else {
            Self::Faded(palette.text)
        }
    }

    pub(super) fn line(self, is_current: bool) -> Color {
        match self {
            Self::Faded(color) => color.into(),
            Self::Solid { sung, .. } if is_current => sung.into(),
            Self::Solid { unsung, .. } => unsung.into(),
        }
    }

    pub(super) fn letter(self, lit: f32) -> Color {
        match self {
            Self::Faded(color) => Rgba {
                a: color.a * (UNSUNG_OPACITY + (CURRENT_OPACITY - UNSUNG_OPACITY) * lit),
                ..color
            }
            .into(),
            Self::Solid { sung, unsung } => mix(unsung, sung, lit).into(),
        }
    }

    pub(super) const fn text_opacity(self, is_current: bool) -> f32 {
        match self {
            Self::Faded(_) if !is_current => UNSUNG_OPACITY,
            Self::Faded(_) | Self::Solid { .. } => CURRENT_OPACITY,
        }
    }

    pub(super) fn line_opacity(self, index: usize, current: Option<usize>) -> f32 {
        match self {
            Self::Faded(_) => faded_opacity(index, current),
            Self::Solid { .. } => CURRENT_OPACITY,
        }
    }

    pub(super) fn current_mark(self, inset: f32) -> Option<El> {
        match self {
            Self::Faded(_) => None,
            Self::Solid { sung, .. } => Some(
                el().key(CURRENT_MARK_KEY)
                    .pin(Some(0.0), Some(inset), None, Some(inset))
                    .w(MARK_WIDTH)
                    .radius(MARK_RADIUS)
                    .fill(sung.into()),
            ),
        }
    }
}

fn faded_opacity(index: usize, current: Option<usize>) -> f32 {
    let Some(current) = current else {
        return UNSUNG_OPACITY;
    };
    match index.abs_diff(current) {
        0 => CURRENT_OPACITY,
        1 => NEAR_OPACITY,
        2 => FAR_OPACITY,
        _ => DISTANT_OPACITY,
    }
}

#[derive(Clone, Copy)]
pub(super) struct LineStyle {
    pub(super) font: TextStyle,
    pub(super) ink: LyricsInk,
}

impl LineStyle {
    pub(super) fn text(&self, line: &LyricLine, is_current: bool) -> El {
        let label = if line.text.is_empty() {
            INSTRUMENTAL_MARK
        } else {
            line.text.as_str()
        };
        text(label.to_owned())
            .w_full()
            .wrap()
            .font(self.font)
            .color(self.ink.line(is_current))
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{AccentColor, WindowMaterial};

    use super::*;
    use crate::{ActiveTheme, Appearance, ContrastLevel, contrast};

    const READABLE: f32 = 7.0;
    const LIT_STEPS: u8 = 20;

    fn palette(appearance: Appearance, contrast: ContrastLevel) -> Palette {
        ActiveTheme::new(
            appearance,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            contrast,
        )
        .palette
    }

    #[test]
    fn increased_contrast_keeps_every_letter_readable_while_it_is_sung() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let palette = palette(appearance, ContrastLevel::Increased);
            let LyricsInk::Solid { sung, unsung } = LyricsInk::new(&palette) else {
                unreachable!("{appearance:?} lyrics are solid");
            };

            for step in 0..=LIT_STEPS {
                let lit = f32::from(step) / f32::from(LIT_STEPS);
                let letter = mix(unsung, sung, lit);
                let reached = contrast(letter, palette.sheet_panel);

                assert!(reached >= READABLE, "{appearance:?} at {lit}: {reached}");
                assert_eq!(LyricsInk::new(&palette).letter(lit), letter.into());
            }
        }
    }

    #[test]
    fn standard_contrast_fades_the_lines_that_are_not_sung() {
        for appearance in [Appearance::Light, Appearance::Dark] {
            let palette = palette(appearance, ContrastLevel::Standard);

            assert_eq!(LyricsInk::new(&palette), LyricsInk::Faded(palette.text));
        }
    }
}
