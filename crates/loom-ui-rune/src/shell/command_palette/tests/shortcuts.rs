use loom_domain::AlbumId;
use rune::{Key, Mods, Shell as RuneShell};

use super::super::view::PALETTE_INPUT_ID;
use super::{FIRST_ALBUM, is_open, open, press, search};
use crate::fixtures::FakeLibrary;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{pump, require_fixture, settle};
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
