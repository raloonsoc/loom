use gpui_kit::{
    App, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, Window, div, px, svg,
};
use loom_domain::Rating;

use crate::assets::IconName;
use crate::theme::palette;

const STAR_GAP: f32 = 2.0;

pub(super) fn star_id(group: impl Into<SharedString>, star: Rating) -> ElementId {
    (group.into(), usize::from(u8::from(star))).into()
}

pub(super) fn chosen_rating(current: Rating, clicked: Rating) -> Rating {
    if current == clicked {
        Rating::Unrated
    } else {
        clicked
    }
}

fn is_filled(rating: Rating, star: Rating) -> bool {
    u8::from(star) <= u8::from(rating)
}

pub(super) fn render_rating_stars<F>(
    group: &SharedString,
    rating: Rating,
    size: f32,
    on_rate: F,
    cx: &App,
) -> impl IntoElement + use<F>
where
    F: Fn(Rating, &mut Window, &mut App) + Clone + 'static,
{
    let stars = Rating::STARS.map(|star| {
        let filled = is_filled(rating, star);
        let on_rate = on_rate.clone();
        div()
            .id(star_id(group.clone(), star))
            .test_support()
            .flex_none()
            .cursor_pointer()
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_rate(chosen_rating(rating, star), window, cx);
            })
            .child(
                svg()
                    .path(
                        if filled {
                            IconName::StarFilled
                        } else {
                            IconName::Star
                        }
                        .path(),
                    )
                    .size(px(size))
                    .text_color(if filled {
                        palette(cx).playing_accent
                    } else {
                        palette(cx).muted_text
                    }),
            )
    });
    div()
        .flex()
        .items_center()
        .gap(px(STAR_GAP))
        .children(stars)
}

#[cfg(test)]
mod tests {
    use loom_domain::Rating;

    use super::{chosen_rating, is_filled};

    #[test]
    fn clicking_another_star_sets_that_rating() {
        assert_eq!(chosen_rating(Rating::Two, Rating::Four), Rating::Four);
    }

    #[test]
    fn clicking_the_current_star_clears_the_rating() {
        assert_eq!(chosen_rating(Rating::Four, Rating::Four), Rating::Unrated);
    }

    #[test]
    fn fills_the_stars_up_to_the_rating() {
        let filled = Rating::STARS.map(|star| is_filled(Rating::Three, star));

        assert_eq!(filled, [true, true, true, false, false]);
    }

    #[test]
    fn leaves_every_star_empty_when_unrated() {
        assert!(
            Rating::STARS
                .into_iter()
                .all(|star| !is_filled(Rating::Unrated, star))
        );
    }
}
