use std::sync::Arc;

use loom_domain::{MotionPreference, Settings};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::super::Sheet;
use super::super::output_picker::{OUTPUT_CHIP_KEY, OUTPUT_MENU_KEY};
use super::{default_tracks, play_first, tick};
use crate::background::manual::ManualExecutor;
use crate::fixtures::FakeLibrary;
use crate::shell::library::Browser;
use crate::shell::test_support::{albums_settings, click, open_library, pump, settle};
use crate::shell::{MenuTarget, Shell};

const ACTION_MENU: &str = "action-menu";
const SORT_BUTTON: &str = "album-sort";
const SORT_MENU: &str = "album-sort-menu";
const PALETTE_INPUT: &str = "command-palette-input";
const PLAYLIST_NAME: &str = "sidebar-new-playlist-name";

type Opened = (Runtime<Shell>, Arc<ManualExecutor>);

fn still() -> Settings {
    Settings {
        motion: MotionPreference::Reduced,
        ..albums_settings()
    }
}

fn playing(settings: Settings) -> Opened {
    let Some((mut runtime, executor, connector)) = open_library(FakeLibrary::default(), settings)
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(rune::KeyPlatform::Mac);
    play_first(
        &mut runtime,
        &connector,
        loom_domain::PlaybackState::Playing,
    );
    tick(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor)
}

fn expand(opened: &mut Opened) {
    opened
        .0
        .update(|shell: &mut Shell, tx| shell.expand_now_playing(tx));
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
}

fn press(opened: &mut Opened, key: Key, mods: Mods) {
    opened.0.key(KeyEvent { key, mods });
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
}

fn escape(opened: &mut Opened) {
    press(opened, Key::Escape, Mods::NONE);
}

fn sheet_is_open(opened: &Opened) -> bool {
    opened.0.state.browser().map(Browser::sheet) == Some(Sheet::Open)
}

fn shows(opened: &Opened, key: &str) -> bool {
    opened.0.find(key).is_some()
}

fn assert_closes_first(opened: &mut Opened, overlay: &str) {
    assert!(shows(opened, overlay), "{overlay} is open");
    assert!(sheet_is_open(opened));
    escape(opened);
    assert!(!shows(opened, overlay), "escape closes {overlay}");
    assert!(sheet_is_open(opened), "{overlay} takes escape first");
    escape(opened);
    assert!(!sheet_is_open(opened), "the next escape closes now playing");
}

#[test]
fn escape_closes_now_playing() {
    let mut opened = playing(still());
    expand(&mut opened);
    assert!(sheet_is_open(&opened));
    escape(&mut opened);
    assert!(!sheet_is_open(&opened));
}

#[test]
fn the_output_menu_takes_escape_first() {
    let mut opened = playing(still());
    expand(&mut opened);
    click(&mut opened.0, OUTPUT_CHIP_KEY);
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
    assert_closes_first(&mut opened, OUTPUT_MENU_KEY);
}

#[test]
fn an_action_menu_takes_escape_first() {
    let mut opened = playing(still());
    expand(&mut opened);
    let Some(track) = default_tracks().into_iter().next() else {
        unreachable!("the fixture album has a track");
    };
    opened.0.update(move |shell, tx| {
        shell.open_action_menu(MenuTarget::track(track), (600.0, 300.0), tx);
    });
    settle(&mut opened.0);
    assert_closes_first(&mut opened, ACTION_MENU);
}

#[test]
fn the_album_sort_menu_takes_escape_first() {
    let mut opened = playing(still());
    click(&mut opened.0, SORT_BUTTON);
    settle(&mut opened.0);
    expand(&mut opened);
    assert_closes_first(&mut opened, SORT_MENU);
}

#[test]
fn the_search_palette_takes_escape_first() {
    let mut opened = playing(still());
    press(&mut opened, Key::Command('k'), Mods::CMD);
    expand(&mut opened);
    assert_closes_first(&mut opened, PALETTE_INPUT);
}

#[test]
fn a_focused_text_field_takes_escape_first() {
    let mut opened = playing(still());
    expand(&mut opened);
    opened.0.update(Shell::start_playlist_naming);
    settle(&mut opened.0);
    assert_eq!(opened.0.presented_focus_key(), Some(PLAYLIST_NAME));
    escape(&mut opened);
    assert!(sheet_is_open(&opened), "the field takes escape first");
    assert_ne!(opened.0.presented_focus_key(), Some(PLAYLIST_NAME));
    escape(&mut opened);
    assert!(!sheet_is_open(&opened));
}
