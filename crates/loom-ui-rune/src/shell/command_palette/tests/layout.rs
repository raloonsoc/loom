use rune::{Key, Mods};

use super::super::view::PALETTE_ID;
use super::{open, press};
use crate::shell::test_support::require_fixture;

const SMALL_WIDTH: f32 = 480.0;
const SMALL_HEIGHT: f32 = 400.0;
const IDLE_HEIGHT_SHARE: f32 = 0.6;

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
