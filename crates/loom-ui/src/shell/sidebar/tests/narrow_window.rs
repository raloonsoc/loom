use loom_domain::SidebarMode;
use rune::Runtime;

use super::super::SIDEBAR_ID;
use super::super::rail::{COMPACT_WIDTH, SIDEBAR_WIDTH, TOGGLE_SIDEBAR_ID};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::playlist_shelf::NEW_PLAYLIST_ID;
use crate::shell::test_support::{albums_settings, click, open_library, require_fixture, settle};

const HEIGHT: f32 = 800.0;
const WIDE: f32 = 1041.0;
const NARROW: f32 = 1040.0;

fn open() -> Runtime<Shell> {
    require_fixture(open_library(FakeLibrary::default(), albums_settings())).0
}

fn resize(runtime: &mut Runtime<Shell>, width: f32) {
    runtime.set_viewport((width, HEIGHT), 1.0);
    settle(runtime);
}

fn sidebar(runtime: &Runtime<Shell>) -> f32 {
    require_fixture(runtime.presented(SIDEBAR_ID)).0[2]
}

#[test]
fn the_sidebar_becomes_compact_in_a_narrow_window_and_comes_back() {
    let mut runtime = open();
    resize(&mut runtime, WIDE);
    assert_eq!(sidebar(&runtime), SIDEBAR_WIDTH);

    resize(&mut runtime, NARROW);
    assert_eq!(sidebar(&runtime), COMPACT_WIDTH);
    assert_eq!(runtime.state.settings.sidebar, SidebarMode::Expanded);

    resize(&mut runtime, WIDE);
    assert_eq!(sidebar(&runtime), SIDEBAR_WIDTH);
}

#[test]
fn the_button_opens_the_sidebar_of_a_narrow_window_without_changing_the_wide_one() {
    let mut runtime = open();
    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    resize(&mut runtime, NARROW);
    assert_eq!(sidebar(&runtime), COMPACT_WIDTH);

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    settle(&mut runtime);
    assert_eq!(sidebar(&runtime), SIDEBAR_WIDTH);
    assert_eq!(runtime.state.settings.sidebar, SidebarMode::Compact);

    resize(&mut runtime, WIDE);
    assert_eq!(sidebar(&runtime), COMPACT_WIDTH);
}

#[test]
fn the_sidebar_stays_open_while_a_playlist_gets_its_name() {
    let mut runtime = open();
    click(&mut runtime, NEW_PLAYLIST_ID);
    resize(&mut runtime, NARROW);
    assert_eq!(sidebar(&runtime), SIDEBAR_WIDTH);

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    settle(&mut runtime);
    assert_eq!(sidebar(&runtime), COMPACT_WIDTH);
}
