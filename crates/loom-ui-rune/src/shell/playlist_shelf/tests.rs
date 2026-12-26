use loom_domain::Settings;
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{NEW_PLAYLIST_ID, NEW_PLAYLIST_NAME_ID, entry_id};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const NEW_PLAYLIST: usize = 2;

fn open_default() -> (
    Runtime<Shell>,
    std::sync::Arc<crate::background::manual::ManualExecutor>,
    std::sync::Arc<crate::fixtures::FakeConnector>,
) {
    require_fixture(open_library(FakeLibrary::default(), Settings::default()))
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn type_text(runtime: &mut Runtime<Shell>, text: &str) {
    runtime.key(KeyEvent {
        key: Key::Text(text.to_owned()),
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn shelf(runtime: &Runtime<Shell>) -> Option<&super::PlaylistShelf> {
    runtime
        .state
        .browser()
        .map(|browser| &browser.playlist_shelf)
}

fn stored_names(runtime: &Runtime<Shell>) -> Vec<String> {
    if let Some(browser) = runtime.state.browser() {
        browser
            .playlists
            .entries
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect()
    } else {
        Vec::new()
    }
}

#[test]
fn pressing_enter_in_the_naming_field_creates_the_playlist() {
    let (mut runtime, executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.naming));
    assert_eq!(runtime.presented_focus_key(), Some(NEW_PLAYLIST_NAME_ID));

    type_text(&mut runtime, "Road trip");
    press(&mut runtime, Key::Enter);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert!(stored_names(&runtime).contains(&"Road trip".to_owned()));
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_some());
    let opened = runtime
        .state
        .browser()
        .and_then(|browser| browser.playlist.as_ref())
        .map(|page| page.title.clone());
    assert_eq!(opened, Some(Some("Road trip".to_owned())));
}

#[test]
fn escape_cancels_naming_without_creating_a_playlist() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "Nope");

    press(&mut runtime, Key::Escape);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.playlist.is_none())
    );
    assert!(runtime.find(NEW_PLAYLIST_NAME_ID).is_none());
}

#[test]
fn leaving_the_field_cancels_naming() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "Blurred");

    click(&mut runtime, LibraryView::Albums.entry_id());

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
}

#[test]
fn an_empty_name_does_not_create_a_playlist() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "   ");

    press(&mut runtime, Key::Enter);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
}
