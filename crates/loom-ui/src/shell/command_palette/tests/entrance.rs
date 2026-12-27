use rune::{Key, Mods};

use super::super::view::{PALETTE_FRAME_ID, PALETTE_ID};
use super::{open, press};
use crate::shell::Shell;
use crate::shell::test_support::{backdrop_blur, settle};

fn top_of(runtime: &rune::Runtime<Shell>) -> Option<f32> {
    runtime.presented(PALETTE_ID).map(|(rect, _)| rect[1])
}

#[test]
fn every_opening_of_the_palette_slides_it_into_place() {
    let mut opened = open();

    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    let first_entry = top_of(&opened.0);
    settle(&mut opened.0);
    let settled = top_of(&opened.0);
    press(&mut opened.0, Key::Escape, Mods::NONE);
    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    let second_entry = top_of(&opened.0);

    assert!(settled.is_some());
    assert!(
        first_entry > settled,
        "{first_entry:?} starts below {settled:?}"
    );
    assert!(second_entry > settled, "reopening replays the entrance");
}

#[test]
fn with_reduced_motion_the_palette_appears_in_place() {
    let mut opened = open();
    opened.0.set_system_reduced_motion(true);

    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    let first_frame = top_of(&opened.0);
    settle(&mut opened.0);

    assert!(first_frame.is_some());
    assert_eq!(first_frame, top_of(&opened.0));
}

#[test]
fn the_palette_blurs_the_page_from_its_first_frame() {
    let mut opened = open();

    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    let frame_opacity = opened
        .0
        .presented(PALETTE_FRAME_ID)
        .map(|(_, opacity)| opacity);
    assert!(backdrop_blur(&opened.0, PALETTE_ID) > 0.0);
    assert_eq!(frame_opacity, Some(1.0), "a fading parent hides the blur");
}
