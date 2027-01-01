use loom_audio::Command;
use loom_domain::{AlbumId, QueuePlacement};
use rune::{Key, Mods, Runtime};

use super::super::actions::{PaletteAction, SONG_ACTIONS};
use super::super::entries::Filter;
use super::super::rows::TOP_RESULT_ID;
use super::{
    EXACT_TITLE, FIRST_ALBUM, is_open, open, palette, press, search, search_for, shows,
    start_playing,
};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::test_support::{click, pump, require_fixture, settle};

fn select_albums(runtime: &mut Runtime<Shell>) -> Option<()> {
    while palette(runtime).map(|palette| palette.filter)? != Filter::Albums {
        press(runtime, Key::Tab, Mods::NONE);
    }
    Some(())
}

#[test]
fn the_add_to_queue_shortcut_appends_the_selected_album() {
    let mut opened = open();
    start_playing(&mut opened);
    search(&mut opened);
    assert!(select_albums(&mut opened.0).is_some());

    press(
        &mut opened.0,
        Key::Text("a".to_owned()),
        Mods {
            shift: true,
            ..Mods::CMD
        },
    );
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    let album = AlbumId::try_from(FIRST_ALBUM)
        .ok()
        .and_then(|album| FakeLibrary::tracks(&album).ok());
    assert!(album.is_some(), "the album's tracks are valid");
    assert_eq!(
        opened.2.player.commands().pop(),
        album.map(|tracks| Command::Insert {
            tracks,
            placement: QueuePlacement::Last,
        })
    );
    assert!(!is_open(&opened.0), "queueing closes the palette");
}

#[test]
fn the_refresh_shortcut_refreshes_outside_the_palette_and_starts_radio_inside() {
    let mut opened = open();
    let before = opened.2.library.album_requests().len();

    press(&mut opened.0, Key::Command('r'), Mods::CMD);
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    let refreshed = opened.2.library.album_requests().len();
    assert!(refreshed > before, "the shortcut refreshes the library");

    search(&mut opened);
    press(&mut opened.0, Key::Command('r'), Mods::CMD);
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    assert_eq!(opened.2.library.album_requests().len(), refreshed);
    assert!(!is_open(&opened.0), "starting a radio closes the palette");
    assert!(
        !opened.2.player.commands().is_empty(),
        "the radio starts playing"
    );
}

#[test]
fn an_album_offers_only_queue_actions() {
    let mut opened = open();
    search(&mut opened);
    assert!(select_albums(&mut opened.0).is_some());

    assert!(shows(&mut opened.0, PaletteAction::PlayNext.row_id()));
    assert!(shows(&mut opened.0, PaletteAction::AddToQueue.row_id()));
    assert!(!shows(&mut opened.0, PaletteAction::StartRadio.row_id()));

    click(&mut opened.0, PaletteAction::PlayNext.row_id());
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    assert!(!is_open(&opened.0), "the action runs from a click");
    let played = opened.2.player.commands();
    assert!(
        matches!(played.as_slice(), [Command::Play(_)]),
        "with nothing playing the album starts"
    );
}

fn inside(runtime: &Runtime<Shell>, key: &str, outer: &str) -> bool {
    let ([x, y, w, h], _) = require_fixture(runtime.presented(key));
    let ([left, top, width, height], _) = require_fixture(runtime.presented(outer));
    x >= left && y >= top && x + w <= left + width && y + h <= top + height
}

#[test]
fn the_actions_of_the_best_result_sit_inside_its_card() {
    let mut opened = open();
    search_for(&mut opened, EXACT_TITLE);
    settle(&mut opened.0);

    for action in SONG_ACTIONS {
        assert!(inside(&opened.0, action.best_id(), TOP_RESULT_ID));
        assert!(!shows(&mut opened.0, action.row_id()));
    }
}

#[test]
fn another_selected_result_keeps_its_actions_apart_and_the_card_keeps_its_own() {
    let mut opened = open();
    search_for(&mut opened, EXACT_TITLE);
    settle(&mut opened.0);
    let card = require_fixture(opened.0.presented(TOP_RESULT_ID)).0;

    press(&mut opened.0, Key::Down, Mods::NONE);
    settle(&mut opened.0);

    assert_eq!(
        require_fixture(opened.0.presented(TOP_RESULT_ID))
            .0
            .map(f32::to_bits),
        card.map(f32::to_bits)
    );
    for action in SONG_ACTIONS {
        assert!(inside(&opened.0, action.best_id(), TOP_RESULT_ID));
        assert!(shows(&mut opened.0, action.row_id()));
    }
}

#[test]
fn the_buttons_of_the_card_act_on_the_best_result_whatever_is_selected() {
    let mut opened = open();
    search_for(&mut opened, EXACT_TITLE);
    press(&mut opened.0, Key::Down, Mods::NONE);
    settle(&mut opened.0);

    click(&mut opened.0, PaletteAction::PlayNext.best_id());
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);

    assert!(!is_open(&opened.0));
    let commands = opened.2.player.commands();
    let [Command::Play(queue)] = commands.as_slice() else {
        unreachable!("with nothing playing the song starts: {commands:?}");
    };
    assert_eq!(
        queue.current().map(|track| track.title.as_str()),
        Some(EXACT_TITLE)
    );
}
