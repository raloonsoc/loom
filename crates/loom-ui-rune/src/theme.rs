mod accent;
mod active;
mod backdrop;
mod color;
mod contrast;
mod fonts;
mod palette;
mod text;

pub use accent::{accent_color, hue_color, with_accent};
pub(crate) use active::FOCUS_RING_WIDTH;
pub use active::{ActiveTheme, Appearance, ButtonColors, InputColors};
pub use backdrop::{Veil, backdrop_tone, over_backdrop, veil};
pub use color::Rgba;
pub use contrast::{contrast, darken, lighten, luminance, mix, readable_on};
pub use fonts::{FONT_FAMILIES, FONTS, MONO_FONT_FAMILY, UI_FONT_FAMILY};
pub use palette::{DARK, LIGHT, Palette};
pub(crate) use text::{gpui_scaled_text_style, gpui_text_style};

#[cfg(test)]
fn gpui_const_value<'a>(source: &'a str, declaration: &str) -> Option<&'a str> {
    source.lines().find_map(|line| {
        let value = line.trim().strip_prefix(declaration)?;
        value.strip_suffix(';')
    })
}
