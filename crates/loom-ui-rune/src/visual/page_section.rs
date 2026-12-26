use rune::{El, Spring, TextStyle, col, text};

use crate::Palette;

const STATUS_SIZE: f32 = 15.0;
const STATUS_WEIGHT: f32 = 400.0;
const HEADING_SIZE: f32 = 18.0;
const HEADING_WEIGHT: f32 = 600.0;
const HEADING_GAP: f32 = 12.0;

#[must_use]
pub fn status_text(message: impl Into<String>, palette: &Palette) -> El {
    text(message.into())
        .font(TextStyle::new(STATUS_SIZE, STATUS_WEIGHT))
        .color(palette.muted_text.into())
        .motion(Spring::NONE)
}

#[must_use]
pub fn page_section(heading: &'static str, body: El) -> El {
    col()
        .gap(HEADING_GAP)
        .motion(Spring::NONE)
        .child(text(heading).font(TextStyle::new(HEADING_SIZE, HEADING_WEIGHT)))
        .child(body)
}
