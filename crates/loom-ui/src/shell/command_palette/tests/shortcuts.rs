use std::time::SystemTime;

use loom_domain::AlbumId;
use rune::{Key, Mods, Shell as RuneShell};

use super::super::view::PALETTE_INPUT_ID;
use super::{FIRST_ALBUM, is_open, open, open_with_connector, press, search, start_playing};
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::player_bar::{EXPAND_KEY, SHEET_SLIDE, Sheet};
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, pump, require_fixture, settle};
use crate::shell::{MenuTarget, Page, SettingsSection};

fn first_track() -> loom_domain::Track {
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    let tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    require_fixture(tracks.into_iter().next())
}

fn open_action_menu(runtime: &mut rune::Runtime<crate::shell::Shell>) {
    let track = first_track();
    runtime.update(|shell, tx| shell.open_action_menu(MenuTarget::track(track), (20.0, 20.0), tx));
    settle(runtime);
}

#[test]
fn cmd_k_opens_the_palette_over_an_open_action_menu() {
    let mut opened = open();
    open_action_menu(&mut opened.0);
    assert!(opened.0.state.menu_target().is_some());

    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    assert!(is_open(&opened.0));
    assert!(opened.0.state.menu_target().is_none());
    assert_eq!(opened.0.presented_focus_key(), Some(PALETTE_INPUT_ID));
}

#[test]
fn opening_the_palette_collapses_the_sheet() {
    let mut opened = open_with_connector(FakeConnector::with_library(FakeLibrary::default()));
    opened.0.set_wall_time(SystemTime::UNIX_EPOCH);
    start_playing(&mut opened);
    click(&mut opened.0, EXPAND_KEY);
    opened.0.frame(SHEET_SLIDE.as_secs_f64());
    opened.1.advance(SHEET_SLIDE);
    pump(&mut opened.0, &opened.1);
    opened.0.frame(0.0);
    assert_eq!(sheet_state(&opened.0), Some(Sheet::Open));
    let open_level = opened
        .0
        .state
        .browser()
        .and_then(|browser| browser.player.as_ref())
        .map_or(0.0, |player| player.immersion().shown);
    assert!(open_level > 0.5, "open level {open_level}");

    press(&mut opened.0, Key::Command('k'), Mods::CMD);

    assert!(is_open(&opened.0));
    assert_eq!(sheet_state(&opened.0), Some(Sheet::Closing));
    let level = opened
        .0
        .state
        .browser()
        .and_then(|browser| browser.player.as_ref())
        .map_or(0.0, |player| player.immersion().shown);
    assert!(
        level > 0.5,
        "the sheet slides out instead of snapping: {level}"
    );
    opened.0.frame(SHEET_SLIDE.as_secs_f64());
    opened.1.advance(SHEET_SLIDE);
    pump(&mut opened.0, &opened.1);
    opened.0.frame(0.0);
    assert_eq!(sheet_state(&opened.0), Some(Sheet::Closed));
}

fn sheet_state(runtime: &rune::Runtime<crate::shell::Shell>) -> Option<Sheet> {
    runtime
        .state
        .browser()
        .and_then(|browser| browser.player.as_ref())
        .map(|player| player.sheet)
}

#[test]
fn shell_shortcuts_work_while_the_action_menu_is_open() {
    let mut opened = open();
    open_action_menu(&mut opened.0);

    press(&mut opened.0, Key::Command('1'), Mods::CMD);

    assert_eq!(
        opened.0.state.screen_page(),
        Some(Page::Library(LibraryView::Albums))
    );
    assert!(opened.0.state.menu_target().is_none());
}

#[test]
fn shell_shortcuts_still_reach_the_shell_while_the_palette_is_open() {
    let mut opened = open();
    search(&mut opened);

    let before = opened.2.library.album_requests().len();
    press(&mut opened.0, Key::Function(5), Mods::NONE);
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
    assert!(opened.2.library.album_requests().len() > before);
    assert!(is_open(&opened.0));

    press(&mut opened.0, Key::Command('1'), Mods::CMD);
    assert_eq!(
        opened.0.state.screen_page(),
        Some(Page::Library(LibraryView::Albums))
    );
    assert!(is_open(&opened.0));

    press(&mut opened.0, Key::Command('2'), Mods::CMD);
    assert_eq!(
        opened.0.state.screen_page(),
        Some(Page::Library(LibraryView::Artists))
    );
    assert!(is_open(&opened.0));

    press(&mut opened.0, Key::Command(','), Mods::CMD);
    assert_eq!(
        opened.0.state.screen_page(),
        Some(Page::Settings(SettingsSection::General))
    );
    assert!(is_open(&opened.0));

    press(&mut opened.0, Key::Command('k'), Mods::CMD);
    assert_eq!(opened.0.presented_focus_key(), Some(PALETTE_INPUT_ID));
    assert!(is_open(&opened.0));

    press(&mut opened.0, Key::Command('q'), Mods::CMD);
    assert_eq!(opened.0.take_shell_request(), Some(RuneShell::Quit));
}
