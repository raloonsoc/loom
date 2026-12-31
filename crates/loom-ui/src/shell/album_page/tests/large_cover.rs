use rune::{Image, Runtime};

use super::super::header::{COVER_KEY, shown_cover};
use super::{FIRST_ALBUM, page};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::page_header::FRAMED_SIZE;
use crate::shell::test_support::{albums_settings, open_library, pump, require_fixture};

const STANDARD_SIDE: u32 = 400;
const LARGE_SIDE: u32 = 1200;
const OPENING_FRAMES: usize = 8;

fn shown_side(runtime: &Runtime<Shell>) -> Option<u32> {
    shown_cover(runtime.state.browser()?, page(runtime)?)
        .and_then(Image::size)
        .map(|[width, _]| width)
}

fn cover_is_drawn(runtime: &Runtime<Shell>) -> bool {
    let elements = runtime.elements();
    let Some(frame) = elements
        .iter()
        .position(|element| element.key.as_deref() == Some(COVER_KEY))
    else {
        return false;
    };
    elements
        .iter()
        .any(|element| element.parent == Some(frame) && element.target[2] >= FRAMED_SIZE)
}

#[test]
fn an_album_opened_from_the_grid_never_loses_its_cover_and_ends_with_the_large_one() {
    let library = FakeLibrary::default().with_full_size_covers();
    let (mut runtime, executor, _) = require_fixture(open_library(library, albums_settings()));
    assert!(runtime.try_click(FIRST_ALBUM).is_ok());
    let mut sides = Vec::new();
    for _ in 0..OPENING_FRAMES {
        runtime.frame(0.0);
        assert!(cover_is_drawn(&runtime), "after {sides:?}");
        sides.extend(shown_side(&runtime));
        executor.run_pending();
    }
    sides.dedup();
    assert_eq!(sides, [STANDARD_SIDE, LARGE_SIDE]);
}

#[test]
fn an_album_opened_again_shows_its_large_cover_at_once() {
    let library = FakeLibrary::default().with_full_size_covers();
    let (mut runtime, executor, _) = require_fixture(open_library(library, albums_settings()));
    for expected in [STANDARD_SIDE, LARGE_SIDE] {
        assert!(runtime.try_click(FIRST_ALBUM).is_ok());
        runtime.frame(0.0);
        assert_eq!(shown_side(&runtime), Some(expected));
        pump(&mut runtime, &executor);
        runtime.update(|shell, _| shell.close_detail());
        runtime.settle_all();
        runtime.frame(0.0);
    }
}
