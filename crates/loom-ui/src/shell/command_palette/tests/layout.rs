use loom_domain::ContrastPreference;
use rune::{Key, Mods};

use super::super::rows::TOP_RESULT_ID;
use super::super::view::PALETTE_ID;
use super::{EXACT_TITLE, open, press, search, search_for};
use crate::shell::test_support::{border_color, require_fixture, settle};

const SMALL_WIDTH: f32 = 480.0;
const SMALL_HEIGHT: f32 = 400.0;
const IDLE_HEIGHT_SHARE: f32 = 0.6;
const FOOTER_KEY: &str = "palette-footer";
const ACTIONS_KEY: &str = "palette-actions";

#[test]
fn the_palette_fits_a_small_window_and_hugs_its_content() {
    let mut opened = open();
    opened.0.set_viewport((SMALL_WIDTH, SMALL_HEIGHT), 1.0);
    opened.0.frame(0.0);
    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    let ([x, y, w, h], _) = require_fixture(opened.0.presented(PALETTE_ID));

    assert!(x > 0.0, "palette left edge inside the viewport");
    assert!(
        x + w < SMALL_WIDTH,
        "palette right edge inside the viewport"
    );
    assert!(y + h < SMALL_HEIGHT, "palette bottom inside the viewport");
    assert!(
        h < SMALL_HEIGHT * IDLE_HEIGHT_SHARE,
        "the palette hugs its content"
    );
}

#[test]
fn the_palette_keeps_the_footer_on_screen_with_results_in_a_short_window() {
    let mut opened = open();
    opened.0.set_viewport((SMALL_WIDTH, SMALL_HEIGHT), 1.0);
    opened.0.frame(0.0);
    search(&mut opened);

    let ([_, _, _, panel_height], _) = require_fixture(opened.0.presented(PALETTE_ID));
    let ([_, footer_y, _, footer_height], _) = require_fixture(opened.0.presented(FOOTER_KEY));
    let ([_, actions_y, _, actions_height], _) = require_fixture(opened.0.presented(ACTIONS_KEY));
    assert!(
        footer_y + footer_height <= SMALL_HEIGHT,
        "the footer stays on screen: {footer_y} + {footer_height} in {SMALL_HEIGHT}"
    );
    assert!(
        actions_y + actions_height <= footer_y,
        "the actions sit above the footer"
    );
    assert!(
        panel_height <= SMALL_HEIGHT,
        "the panel cannot grow past the window"
    );
}

#[test]
fn the_selected_result_has_a_border_only_with_increased_contrast() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let mut opened = open();
        opened
            .0
            .update(move |shell, _| shell.settings.contrast = contrast);
        search_for(&mut opened, EXACT_TITLE);
        settle(&mut opened.0);

        assert_eq!(
            border_color(&opened.0, TOP_RESULT_ID).is_some(),
            contrast == ContrastPreference::Increased
        );
    }
}
