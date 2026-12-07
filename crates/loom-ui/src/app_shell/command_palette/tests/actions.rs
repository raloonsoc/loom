use gpui_kit as gpui;
use gpui_kit::TestAppContext;
use loom_audio::Command;
use loom_domain::{AlbumId, QueuePlacement};

use super::{Opened, open_library, search};
use crate::app_shell::command_palette::actions::PaletteAction;
use crate::app_shell::command_palette::entries::Filter;
use crate::app_shell::player_bar::tests::start_first_track;
use crate::app_shell::test_support::{FakeLibrary, click};
use crate::keymap::{
    ADD_TO_QUEUE_KEYS, NEXT_FILTER_KEYS, REFRESH_LIBRARY_ALTERNATE_KEYS, START_RADIO_KEYS,
};

const FIRST_ALBUM: &str = "album-0";

fn select_albums(opened: &Opened, cx: &mut TestAppContext) -> Option<()> {
    while opened
        .palette(cx)
        .map(|palette| cx.read(|cx| palette.read(cx).filter))?
        != Filter::Albums
    {
        opened.press(cx, NEXT_FILTER_KEYS)?;
    }
    Some(())
}

fn album_requests(opened: &Opened) -> usize {
    opened.connector.library.album_requests().len()
}

#[gpui::test]
fn the_add_to_queue_shortcut_appends_the_selected_album(cx: &mut TestAppContext) {
    let started = start_first_track(cx);
    assert!(started.is_some(), "a track plays");
    let Some((opened, _bar)) = started else {
        return;
    };
    let opened = Opened::from(opened);
    assert!(search(&opened, cx).is_some());
    assert!(select_albums(&opened, cx).is_some());

    assert!(opened.press(cx, ADD_TO_QUEUE_KEYS).is_some());

    let album = AlbumId::try_from(FIRST_ALBUM)
        .ok()
        .and_then(|album| FakeLibrary::tracks(&album).ok());
    assert!(album.is_some(), "the album's tracks are valid");
    assert_eq!(
        opened.connector.player.commands().pop(),
        album.map(|tracks| Command::Insert {
            tracks,
            placement: QueuePlacement::Last,
        })
    );
    assert!(!opened.is_open(cx), "queueing closes the palette");
}

#[gpui::test]
fn the_refresh_shortcut_refreshes_outside_the_palette_and_starts_radio_inside(
    cx: &mut TestAppContext,
) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    let before = album_requests(&opened);

    assert!(opened.press(cx, REFRESH_LIBRARY_ALTERNATE_KEYS).is_some());

    let refreshed = album_requests(&opened);
    assert!(refreshed > before, "the shortcut refreshes the library");

    assert!(search(&opened, cx).is_some());
    assert!(opened.press(cx, START_RADIO_KEYS).is_some());

    assert_eq!(album_requests(&opened), refreshed);
    assert!(!opened.is_open(cx), "starting a radio closes the palette");
    assert!(
        !opened.connector.player.commands().is_empty(),
        "the radio starts playing"
    );
}

#[gpui::test]
fn an_album_offers_only_queue_actions(cx: &mut TestAppContext) {
    let opened = open_library(cx);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    assert!(search(&opened, cx).is_some());
    assert!(select_albums(&opened, cx).is_some());

    assert!(click(cx, opened.window, PaletteAction::PlayNext.row_id()).is_some());

    assert!(!opened.is_open(cx), "the action runs from a click");
    let played = opened.connector.player.commands();
    assert!(
        matches!(played.as_slice(), [Command::Play(_)]),
        "with nothing playing the album starts"
    );
}
