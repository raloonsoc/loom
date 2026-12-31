use rune::{El, col, text};

use super::album_tile::PAGE_PADDING;
use crate::Palette;
use crate::theme::{gpui_scaled_text_style, gpui_text_style};

pub(super) const HEADING_TOP: f32 = 12.0;
const HEADING_BOTTOM: f32 = 18.0;
const HEADING_KEY: &str = "page-heading";
const TITLE_SIZE: f32 = 34.0;
const TITLE_WEIGHT: f32 = 700.0;
const TITLE_LINE: f32 = 1.18;
const TITLE_TRACKING: f32 = -0.028;
const SUMMARY_GAP: f32 = 2.0;
const SUMMARY_SIZE: f32 = 14.0;
const SUMMARY_WEIGHT: f32 = 400.0;

pub(super) fn heading(title: &str, summary: &str, palette: &Palette, scale: f32) -> El {
    let title_style = gpui_scaled_text_style(TITLE_SIZE, TITLE_WEIGHT, TITLE_LINE, scale)
        .tracking(TITLE_SIZE * TITLE_TRACKING);
    let summary_style = gpui_text_style(SUMMARY_SIZE, SUMMARY_WEIGHT, scale);
    col()
        .key(HEADING_KEY)
        .min_w(0.0)
        .gap(SUMMARY_GAP)
        .child(
            text(title.to_owned())
                .wrap()
                .font(title_style)
                .color(palette.text.into()),
        )
        .child(
            text(summary.to_owned())
                .wrap()
                .min_h(summary_style.line_px())
                .font(summary_style)
                .color(palette.muted_text.into()),
        )
}

pub(super) fn headed_page(heading: El, body: El) -> El {
    col()
        .w_full()
        .h_full()
        .px(PAGE_PADDING)
        .pt(HEADING_TOP)
        .child(heading.pb(HEADING_BOTTOM))
        .child(body)
}
