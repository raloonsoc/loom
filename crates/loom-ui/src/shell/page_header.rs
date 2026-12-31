use rune::{El, col, text};

mod title_size;

use super::title_bar::TITLE_BAR_HEIGHT;
use crate::Palette;
use crate::visual::shadow_layer;
use title_size::{MAX_LINES, TitleSize};

pub(super) const PICTURED_HEIGHT: f32 = 368.0;
pub(super) const FRAMED_SIZE: f32 = 196.0;
pub(super) const FRAMED_GAP: f32 = 28.0;
pub(super) const ACTIONS_HEIGHT: f32 = 40.0;
pub(super) const ACTIONS_GAP: f32 = 8.0;
pub(super) const SUMMARY_SIZE: f32 = 15.0;
pub(super) const SUMMARY_WEIGHT: f32 = 400.0;
pub(super) const SUMMARY_TOP: f32 = 14.0;
pub(super) const SUMMARY_BOTTOM: f32 = 20.0;
const SUMMARY_HEIGHT: f32 = 48.0;
const HEADER_BOTTOM: f32 = 24.0;
const TITLE_WIDTH: f32 = 620.0;
const SHADOW_INK: f32 = 0.1;
const SHADOW_WIDE_Y: f32 = 10.0;
const SHADOW_WIDE_SIGMA: f32 = 15.0;
const SHADOW_WIDE_SPREAD: f32 = -3.0;
const SHADOW_NEAR_Y: f32 = 4.0;
const SHADOW_NEAR_SIGMA: f32 = 6.0;
const SHADOW_NEAR_SPREAD: f32 = -4.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backing {
    Picture,
    Page,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Shape {
    pub(super) backing: Backing,
    pub(super) top: f32,
    pub(super) covered_after: f32,
    pub(super) gone_after: f32,
}

impl Shape {
    pub(super) fn over_the_picture(title_top: f32) -> Self {
        Self {
            backing: Backing::Picture,
            top: 0.0,
            covered_after: title_top - TITLE_BAR_HEIGHT,
            gone_after: PICTURED_HEIGHT,
        }
    }

    pub(super) fn on_the_page(padding: f32) -> Self {
        Self {
            backing: Backing::Page,
            top: padding,
            covered_after: padding,
            gone_after: padding + FRAMED_SIZE,
        }
    }
}

pub(super) fn title_top(title: &str, room: f32, scale: f32) -> f32 {
    let below = SUMMARY_TOP + SUMMARY_HEIGHT + SUMMARY_BOTTOM + ACTIONS_HEIGHT + HEADER_BOTTOM;
    let title = TitleSize::fitting(title, title_width(room)).height(scale);
    (TITLE_BAR_HEIGHT + PICTURED_HEIGHT - below - title).max(TITLE_BAR_HEIGHT)
}

fn title_width(room: f32) -> f32 {
    room.min(TITLE_WIDTH)
}

pub(super) fn frame(backing: Backing, content: El) -> El {
    let frame = col().w_full().pb(HEADER_BOTTOM);
    match backing {
        Backing::Picture => frame.min_h(PICTURED_HEIGHT).justify_end(),
        Backing::Page => frame,
    }
    .child(content)
}

pub(super) fn title(
    key: &'static str,
    title: &str,
    room: f32,
    palette: &Palette,
    scale: f32,
) -> El {
    sized_title(
        key,
        title,
        TitleSize::fitting(title, title_width(room)),
        palette,
        scale,
    )
}

pub(super) fn title_beside(
    key: &'static str,
    title: &str,
    room: f32,
    palette: &Palette,
    scale: f32,
) -> El {
    sized_title(
        key,
        title,
        TitleSize::smaller(title, title_width(room)),
        palette,
        scale,
    )
}

fn sized_title(
    key: &'static str,
    title: &str,
    size: TitleSize,
    palette: &Palette,
    scale: f32,
) -> El {
    text(title.to_owned())
        .key(key)
        .max_w(size.width)
        .wrap()
        .max_lines(MAX_LINES)
        .help_when_truncated(title)
        .font(size.style(scale))
        .color(palette.text.into())
}

pub(super) fn raised(cover: El, palette: &Palette) -> El {
    let shadow = palette.drop_shadow(SHADOW_INK);
    cover
        .box_shadow(shadow_layer(
            SHADOW_WIDE_Y,
            SHADOW_WIDE_SIGMA,
            SHADOW_WIDE_SPREAD,
            shadow,
        ))
        .box_shadow(shadow_layer(
            SHADOW_NEAR_Y,
            SHADOW_NEAR_SIGMA,
            SHADOW_NEAR_SPREAD,
            shadow,
        ))
}
