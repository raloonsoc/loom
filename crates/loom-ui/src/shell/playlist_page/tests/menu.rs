use rune::{FileDialogKind, Key, Runtime};

use super::super::{CANCEL_DELETE_ID, CONFIRM_DELETE_ID, MORE_ID};
use super::cover::{PNG_IMAGE, apply, has_custom, saved};
use super::{LONG_PLAYLIST, SHORT_PLAYLIST, open_default, open_page, press, stored_titles};
use crate::shell::Shell;
use crate::shell::action_menu::MENU_KEY;
use crate::shell::test_support::{click, pump, require_fixture, settle};

const SMALL_WINDOW: (f32, f32) = (940.0, 700.0);
const CHOOSE_PHOTO: &str = "Choose photo";
const REMOVE_PHOTO: &str = "Remove photo";
const DELETE: &str = "Delete playlist";

fn labels(runtime: &Runtime<Shell>) -> Vec<String> {
    let ([left, top, width, height], _) = require_fixture(runtime.presented(MENU_KEY));
    runtime
        .elements()
        .into_iter()
        .filter(|element| {
            let [x, y, _, _] = element.rect;
            (left..left + width).contains(&x) && (top..top + height).contains(&y)
        })
        .filter_map(|element| element.text)
        .filter(|text| [CHOOSE_PHOTO, REMOVE_PHOTO, DELETE].contains(&text.as_str()))
        .collect()
}

fn open_menu(runtime: &mut Runtime<Shell>) {
    click(runtime, MORE_ID);
    settle(runtime);
    assert!(runtime.find(MENU_KEY).is_some());
}

fn asks_to_confirm(runtime: &Runtime<Shell>) -> bool {
    runtime.find(CONFIRM_DELETE_ID).is_some() && runtime.find(CANCEL_DELETE_ID).is_some()
}

#[test]
fn the_menu_offers_what_can_be_done_with_the_playlist() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    open_menu(&mut runtime);
    assert_eq!(labels(&runtime), [CHOOSE_PHOTO, DELETE]);
    press(&mut runtime, Key::Escape);

    apply(&mut runtime, PNG_IMAGE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    open_menu(&mut runtime);
    assert_eq!(labels(&runtime), [CHOOSE_PHOTO, REMOVE_PHOTO, DELETE]);
}

#[test]
fn deleting_from_the_menu_asks_before_it_happens() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    open_menu(&mut runtime);

    press(&mut runtime, Key::Backspace);
    settle(&mut runtime);

    assert!(runtime.find(MENU_KEY).is_none());
    assert!(asks_to_confirm(&runtime));
    assert!(stored_titles(&connector, "Playlist 1").is_some());

    click(&mut runtime, CANCEL_DELETE_ID);
    settle(&mut runtime);
    assert!(!asks_to_confirm(&runtime));
    assert!(runtime.find(MORE_ID).is_some());
}

#[test]
fn the_question_before_deleting_fits_in_a_small_window() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, SHORT_PLAYLIST);
    runtime.set_viewport(SMALL_WINDOW, 1.0);
    runtime.update(|shell, _| shell.set_confirming_delete(true));
    settle(&mut runtime);

    for key in [CONFIRM_DELETE_ID, CANCEL_DELETE_ID] {
        let ([x, _, width, _], _) = require_fixture(runtime.presented(key));
        assert!(x + width <= SMALL_WINDOW.0, "{key} ends at {}", x + width);
    }
}

#[test]
fn a_photo_can_be_chosen_with_the_keyboard() {
    let (mut runtime, executor, _connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    open_menu(&mut runtime);

    press(&mut runtime, Key::Text("c".into()));

    assert_eq!(
        runtime.file_dialog().map(|(kind, _)| kind),
        Some(FileDialogKind::Open)
    );
    assert!(runtime.find(MENU_KEY).is_none());
}

#[test]
fn removing_the_photo_from_the_menu_forgets_it() {
    let (mut runtime, executor, connector) = open_default();
    open_page(&mut runtime, &executor, LONG_PLAYLIST);
    apply(&mut runtime, PNG_IMAGE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    open_menu(&mut runtime);

    press(&mut runtime, Key::Text("r".into()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(!has_custom(&runtime));
    assert_eq!(saved(&connector), None);
}
