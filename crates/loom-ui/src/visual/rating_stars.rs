use loom_domain::Rating;
use rune::{Cursor, El, Spring, Tx, el, icon, row};

use crate::{IconName, Palette};

const STAR_GAP: f32 = 2.0;
const CLEAR_RATING_LABEL: &str = "Clear rating";
const RATE_LABELS: [&str; 5] = [
    "Rate 1 star",
    "Rate 2 stars",
    "Rate 3 stars",
    "Rate 4 stars",
    "Rate 5 stars",
];

#[must_use]
pub fn rating_stars<S: 'static>(
    group: impl Into<String>,
    rating: Rating,
    size: f32,
    palette: &Palette,
    on_rate: impl Fn(&mut S, Rating, &mut Tx) + Clone + 'static,
) -> El {
    row()
        .key(group.into())
        .gap(STAR_GAP)
        .items_center()
        .motion(Spring::NONE)
        .children(
            Rating::STARS
                .into_iter()
                .zip(RATE_LABELS)
                .map(|(star, rate_label)| {
                    let count = u8::from(star);
                    let on_rate = on_rate.clone();
                    let (glyph, color) = if count <= u8::from(rating) {
                        (IconName::StarFilled, palette.playing_accent)
                    } else {
                        (IconName::Star, palette.muted_text)
                    };
                    let (next, label) = if star == rating {
                        (Rating::Unrated, CLEAR_RATING_LABEL)
                    } else {
                        (star, rate_label)
                    };
                    el().key(format!("rating-{count}"))
                        .role("button")
                        .label(label)
                        .help(label)
                        .cursor(Cursor::Pointer)
                        .motion(Spring::NONE)
                        .on_press(move |state: &mut S, tx: &mut Tx| on_rate(state, next, tx))
                        .focusable(false)
                        .child(icon(glyph.icon(), size).color(color.into()))
                }),
        )
}
