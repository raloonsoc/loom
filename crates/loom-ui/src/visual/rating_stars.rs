use loom_domain::Rating;
use rune::{Cursor, El, Spring, Tx, el, icon, row};

use crate::{IconName, Palette};

const STAR_GAP: f32 = 2.0;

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
        .children(Rating::STARS.map(|star| {
            let count = u8::from(star);
            let on_rate = on_rate.clone();
            let (glyph, color) = if count <= u8::from(rating) {
                (IconName::StarFilled, palette.playing_accent)
            } else {
                (IconName::Star, palette.muted_text)
            };
            let next = if star == rating {
                Rating::Unrated
            } else {
                star
            };
            el().key(format!("rating-{count}"))
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .on_press(move |state: &mut S, tx: &mut Tx| on_rate(state, next, tx))
                .focusable(false)
                .child(icon(glyph.icon(), size).color(color.into()))
        }))
}
