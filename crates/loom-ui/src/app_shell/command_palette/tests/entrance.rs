use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Pixels, TestAppContext};

use super::{Opened, open_library};
use crate::app_shell::command_palette::view::PALETTE_ID;
use crate::app_shell::entrance::ENTRANCE;
use crate::keymap::{CLOSE_PALETTE_KEYS, FOCUS_SEARCH_KEYS};

fn palette_top(opened: &Opened, cx: &mut TestAppContext) -> Option<Pixels> {
    cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        window
            .try_find(PALETTE_ID)
            .map(|palette| palette.bounds().top())
    })
    .ok()
    .flatten()
}

fn settle(cx: &mut TestAppContext) {
    cx.executor().advance_clock(ENTRANCE);
    cx.run_until_parked();
}

#[gpui::test]
fn every_opening_of_the_palette_slides_it_into_place(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    assert!(opened.press(cx, FOCUS_SEARCH_KEYS).is_some());
    let first_entry = palette_top(&opened, cx);
    settle(cx);
    let settled = palette_top(&opened, cx);
    assert!(opened.press(cx, CLOSE_PALETTE_KEYS).is_some());
    assert!(opened.press(cx, FOCUS_SEARCH_KEYS).is_some());
    let second_entry = palette_top(&opened, cx);

    assert!(settled.is_some());
    assert!(
        first_entry > settled,
        "{first_entry:?} starts below {settled:?}"
    );
    assert!(second_entry > settled, "reopening replays the entrance");
}

#[gpui::test]
fn with_reduced_motion_the_palette_appears_in_place(cx: &mut TestAppContext) {
    cx.update(|cx| cx.set_reduce_motion(true));
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };

    assert!(opened.press(cx, FOCUS_SEARCH_KEYS).is_some());
    let first_frame = palette_top(&opened, cx);
    settle(cx);

    assert!(first_frame.is_some());
    assert_eq!(first_frame, palette_top(&opened, cx));
}
