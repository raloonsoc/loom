mod active;
mod fonts;
mod palette;

#[cfg(test)]
pub(crate) use active::active_appearance;
pub(crate) use active::{Appearance, apply_theme, palette};
pub use fonts::{UI_FONT_FAMILY, register_fonts};
