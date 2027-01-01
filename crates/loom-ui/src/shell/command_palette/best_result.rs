use rune::{El, Spring, col, row, text};

use super::actions;
use super::entries::Entry;
use super::rows::{Row, cover, pressable, render_tag};
use crate::shell::Browser;
use crate::theme::{gpui_scaled_text_style, gpui_text_style};
use crate::visual::{outline_hovered, outline_selected};
use crate::{ActiveTheme, CoverTint, TileShape};

pub(super) const HINT_ID: &str = "palette-best-hint";
const PADDING: f32 = 12.0;
const RADIUS: f32 = 20.0;
const GAP: f32 = 15.0;
const ACTIONS_GAP: f32 = 12.0;
pub(super) const COVER_SIZE: f32 = 68.0;
const COVER_RADIUS: f32 = 14.0;
const TITLE_SIZE: f32 = 19.0;
const TITLE_WEIGHT: f32 = 700.0;
const TITLE_LINE: f32 = 1.32;
const TITLE_TRACKING: f32 = -0.015;
const SUBTITLE_SIZE: f32 = 14.0;
const SUBTITLE_WEIGHT: f32 = 400.0;
const HINT_HEIGHT: f32 = 38.0;
const HINT_PADDING_X: f32 = 16.0;
const HINT_SIZE: f32 = 14.0;
const HINT_WEIGHT: f32 = 600.0;

fn render_hint(hint: &'static str, theme: &ActiveTheme, scale: f32) -> El {
    let colors = theme.button_colors();
    row()
        .key(HINT_ID)
        .h(HINT_HEIGHT)
        .shrink_by(0.0)
        .px(HINT_PADDING_X)
        .items_center()
        .radius(HINT_HEIGHT / 2.0)
        .motion(Spring::NONE)
        .fill(colors.base.into())
        .child(
            text(hint)
                .motion(Spring::NONE)
                .font(gpui_text_style(HINT_SIZE, HINT_WEIGHT, scale))
                .color(colors.label.into()),
        )
}

pub(super) fn render(
    browser: &Browser,
    result: Row,
    entry: Entry,
    selected: bool,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let tint = result.cover.as_ref().map(|id| browser.covers.tint(id));
    let tones = match &tint {
        Some(CoverTint::Ready(colors)) => colors.tones().all,
        Some(CoverTint::Pending | CoverTint::Missing) | None => [].into(),
    };
    let art = cover(browser, &result, COVER_SIZE, palette);
    let art = match result.shape {
        TileShape::Square => art.radius(COVER_RADIUS),
        TileShape::Round => art,
    };
    let title = gpui_scaled_text_style(TITLE_SIZE, TITLE_WEIGHT, TITLE_LINE, scale)
        .tracking(TITLE_SIZE * TITLE_TRACKING);
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(result.title)
                .truncate()
                .motion(Spring::NONE)
                .font(title)
                .color(palette.text.into()),
        )
        .child(
            text(result.subtitle)
                .truncate()
                .motion(Spring::NONE)
                .font(gpui_text_style(SUBTITLE_SIZE, SUBTITLE_WEIGHT, scale))
                .color(palette.muted_text.into()),
        );
    let card = pressable(col(), entry)
        .key(result.id)
        .padding(PADDING)
        .gap(ACTIONS_GAP)
        .radius(RADIUS)
        .fill(theme.best_result(&tones, selected).into())
        .child(
            row()
                .w_full()
                .items_center()
                .gap(GAP)
                .child(art)
                .child(words)
                .children(result.tag.map(|tag| render_tag(tag, palette, scale)))
                .children(selected.then(|| render_hint(result.hint, theme, scale))),
        )
        .child(actions::inside_card(entry, selected, theme, scale));
    if selected {
        outline_selected(card, palette)
    } else {
        outline_hovered(card, palette).hover_fill(theme.best_result(&tones, true).into())
    }
}
