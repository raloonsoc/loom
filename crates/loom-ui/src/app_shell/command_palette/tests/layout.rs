use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AppContext, Bounds, Pixels, Point, TestAppContext, px, size};

use super::{Opened, open_library};
use crate::app_shell::command_palette::view::PALETTE_ID;
use crate::keymap::FOCUS_SEARCH_KEYS;

const SMALL_WIDTH: f32 = 480.0;
const SMALL_HEIGHT: f32 = 400.0;
const IDLE_HEIGHT_SHARE: f32 = 0.6;

fn palette_and_viewport(
    opened: &Opened,
    cx: &mut TestAppContext,
) -> Option<(Bounds<Pixels>, Bounds<Pixels>)> {
    cx.update_window(opened.window, |_, window, cx| {
        window.render_frame(cx);
        let viewport = Bounds::new(Point::default(), window.viewport_size());
        (window.find(PALETTE_ID).bounds(), viewport)
    })
    .ok()
}

#[gpui::test]
fn the_palette_fits_a_small_window_and_hugs_its_content(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    cx.simulate_window_resize(opened.window, size(px(SMALL_WIDTH), px(SMALL_HEIGHT)));
    cx.run_until_parked();
    opened.press(cx, FOCUS_SEARCH_KEYS);

    let measured = palette_and_viewport(&opened, cx);
    assert!(measured.is_some(), "the window is open");
    let Some((palette, viewport)) = measured else {
        return;
    };

    assert!(
        palette.left() > viewport.left(),
        "{palette:?} in {viewport:?}"
    );
    assert!(
        palette.right() < viewport.right(),
        "{palette:?} in {viewport:?}"
    );
    assert!(
        palette.bottom() < viewport.bottom(),
        "{palette:?} in {viewport:?}"
    );
    assert!(
        palette.size.height < viewport.size.height * IDLE_HEIGHT_SHARE,
        "{palette:?} in {viewport:?}"
    );
}
