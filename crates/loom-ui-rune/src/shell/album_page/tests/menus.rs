use loom_domain::Favorite;
use rune::{Key, KeyEvent, Mods};

use super::super::menus::ALBUM_MORE_ID;
use super::super::tracks::{track_id, track_more_id};
use super::{FIRST_ALBUM, LAST_TRACK, THIRD_TRACK, favorite_of, page, right_click};
use crate::fixtures::FakeLibrary;
use crate::shell::action_menu::MENU_KEY;
use crate::shell::test_support::{click, open_album_page, pump, settle};

#[test]
fn right_clicking_a_song_opens_the_menu_for_that_song() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    right_click(&mut runtime, &track_id(THIRD_TRACK));
    settle(&mut runtime);
    assert!(runtime.find(MENU_KEY).is_some());
    let Some(track) = page(&runtime).and_then(|page| {
        page.loaded()
            .and_then(|a| a.tracks.get(THIRD_TRACK).cloned())
    }) else {
        unreachable!("the album loaded");
    };
    assert_eq!(
        runtime.state.menu_target(),
        Some(crate::shell::MenuTarget::Track {
            track: Box::new(track),
            entry: None,
        })
    );
}

#[test]
fn the_more_button_opens_the_menu_for_that_song() {
    let Some((mut runtime, _executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_more_id(LAST_TRACK));
    settle(&mut runtime);
    assert_eq!(
        connector.player.commands(),
        Vec::<loom_audio::Command>::new()
    );
    let Some(track) = page(&runtime).and_then(|page| {
        page.loaded()
            .and_then(|a| a.tracks.get(LAST_TRACK).cloned())
    }) else {
        unreachable!("the album loaded");
    };
    assert_eq!(
        runtime.state.menu_target(),
        Some(crate::shell::MenuTarget::Track {
            track: Box::new(track),
            entry: None,
        })
    );
}

#[test]
fn the_album_header_menu_goes_to_the_artist() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, ALBUM_MORE_ID);
    settle(&mut runtime);
    let Some(album) = page(&runtime).and_then(|page| page.loaded().map(|a| a.album.clone())) else {
        unreachable!("the album loaded");
    };
    assert_eq!(
        runtime.state.menu_target(),
        Some(crate::shell::MenuTarget::Album(Box::new(album)))
    );
    runtime.key(KeyEvent {
        key: Key::Text("r".into()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    settle(&mut runtime);
    assert!(runtime.find(MENU_KEY).is_none());
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.artist.is_some() && browser.album.is_none())
    );
}

#[test]
fn the_menu_favorite_updates_the_album_page_row() {
    let Some((mut runtime, executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    right_click(&mut runtime, &track_id(THIRD_TRACK));
    settle(&mut runtime);
    runtime.key(KeyEvent {
        key: Key::Text("l".into()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(favorite_of(&runtime, THIRD_TRACK), Some(Favorite::Starred));
    assert!(runtime.find(MENU_KEY).is_none());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(favorite_of(&runtime, THIRD_TRACK), Some(Favorite::Starred));
}
