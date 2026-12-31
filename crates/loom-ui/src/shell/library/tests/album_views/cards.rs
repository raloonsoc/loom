use loom_audio::Command;
use loom_domain::{AlbumId, ContrastPreference, Settings};
use rune::{ElementInfo, Runtime};

use super::{LIST_BUTTON, has_text};
use crate::fixtures::FakeLibrary;
use crate::shell::test_support::{
    albums_settings, click, open_library, pump, require_fixture, settle,
};
use crate::shell::{AlbumFilter, LibraryView};
use crate::{MusicLibrary, Shell};

const HEADING: &str = "page-heading";
const COVER: &str = "card-cover";
const SECOND_ALBUM: &str = "album-1";
const PLAY: &str = "album-card-play";
const PLAY_TASK: &str = "loom-instant-mix";
const ROOT: &str = "title-bar-root";
const TITLE_BAR: &str = "title-bar-main";
const LAYOUT: &str = "album-layout";
const TITLE_BAR_BOTTOM: f32 = 52.0;
const ABOVE_THE_HEADING: f32 = 12.0;
const TOLERANCE: f32 = 0.5;
const BROWSED: [LibraryView; 5] = [
    LibraryView::Albums,
    LibraryView::Artists,
    LibraryView::Genres,
    LibraryView::Years,
    LibraryView::Favorites,
];

fn found(runtime: &Runtime<Shell>, key: &str) -> Option<ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn inside(runtime: &Runtime<Shell>, outer: &str, key: &str) -> ElementInfo {
    let [left, top, width, height] = require_fixture(found(runtime, outer)).rect;
    let element = runtime
        .elements()
        .into_iter()
        .filter(|element| element.key.as_deref() == Some(key))
        .find(|element| {
            let [x, y, ..] = element.rect;
            (left..left + width).contains(&x) && (top..top + height).contains(&y)
        });
    require_fixture(element)
}

fn hover(runtime: &mut Runtime<Shell>, key: &str) {
    let [x, y, width, height] = require_fixture(found(runtime, key)).rect;
    runtime.pointer_move(x + width / 2.0, y + height / 2.0);
    settle(runtime);
}

fn words_in_the_title_bar(runtime: &Runtime<Shell>, words: &str) -> bool {
    let bar = require_fixture(found(runtime, TITLE_BAR)).rect;
    runtime.elements().into_iter().any(|element| {
        element.text.as_deref() == Some(words)
            && element.rect[0] >= bar[0]
            && element.rect[1] < TITLE_BAR_BOTTOM
    })
}

#[test]
fn a_cover_fills_its_place_and_lines_up_with_the_name_of_the_page() {
    let (runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let heading = require_fixture(found(&runtime, HEADING)).rect;
    let card = require_fixture(found(&runtime, "album-0")).rect;
    let cover = inside(&runtime, "album-0", COVER);

    assert!((cover.rect[0] - heading[0]).abs() <= TOLERANCE);
    assert!((cover.rect[2] - card[2]).abs() <= TOLERANCE);
    assert_eq!(cover.radius.to_bits(), 16.0_f32.to_bits());
}

#[test]
fn every_page_with_a_grid_starts_close_to_the_title_bar_and_is_named_once() {
    for contrast in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let settings = Settings {
            contrast,
            ..albums_settings()
        };
        let (mut runtime, executor, _) =
            require_fixture(open_library(FakeLibrary::default(), settings));
        for view in BROWSED {
            runtime.update(move |shell, tx| shell.show_view(view, tx));
            pump(&mut runtime, &executor);
            settle(&mut runtime);
            let heading = require_fixture(found(&runtime, HEADING)).rect;

            assert!(
                (heading[1] - TITLE_BAR_BOTTOM - ABOVE_THE_HEADING).abs() <= TOLERANCE,
                "{view:?} {heading:?}"
            );
            assert!(!words_in_the_title_bar(&runtime, view.label()), "{view:?}");
            assert!(found(&runtime, ROOT).is_none(), "{view:?}");
        }
    }
}

#[test]
fn the_albums_of_a_genre_have_a_way_back_to_the_genres() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    runtime.update(|shell, tx| {
        shell.show_view(LibraryView::Genres, tx);
        shell.open_album_filter(AlbumFilter::Genre("Rock".to_owned()));
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(words_in_the_title_bar(&runtime, "Genres"));
    assert!(!words_in_the_title_bar(&runtime, "Rock"));
    assert!(has_text(&runtime, "Rock"));
    click(&mut runtime, ROOT);
    settle(&mut runtime);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.filtered.is_none())
    );
    assert!(found(&runtime, ROOT).is_none());
}

#[test]
fn play_shows_over_a_cover_and_plays_the_album_without_opening_it() {
    let (mut runtime, executor, connector) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let resting = inside(&runtime, SECOND_ALBUM, PLAY).opacity;
    assert!(resting <= f32::EPSILON, "{resting}");

    hover(&mut runtime, SECOND_ALBUM);
    let play = inside(&runtime, SECOND_ALBUM, PLAY);
    assert!(play.opacity >= 1.0, "{}", play.opacity);
    let cover = inside(&runtime, SECOND_ALBUM, COVER).rect;
    let gaps = [
        cover[0] + cover[2] - play.rect[0] - play.rect[2],
        cover[1] + cover[3] - play.rect[1] - play.rect[3],
    ];
    assert!(gaps.into_iter().all(|gap| (gap - 10.0).abs() <= TOLERANCE));

    let center = [0, 1].map(|axis| play.rect[axis] + play.rect[axis + 2] / 2.0);
    runtime.pointer_move(center[0], center[1]);
    runtime.pointer_down(center[0], center[1]);
    runtime.pointer_up(center[0], center[1]);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let queue = connector
        .player
        .commands()
        .into_iter()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        });
    let queue = require_fixture(queue);
    let queued: Vec<_> = queue
        .current()
        .into_iter()
        .chain(queue.upcoming())
        .cloned()
        .collect();
    let album = require_fixture(AlbumId::try_from(SECOND_ALBUM).ok());
    assert_eq!(
        queued,
        require_fixture(connector.library.album(&album).ok()).tracks
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.album.is_none())
    );
}

#[test]
fn an_album_that_cannot_be_loaded_says_so() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    executor.refuse(PLAY_TASK);
    let album = require_fixture(AlbumId::try_from(SECOND_ALBUM).ok());
    runtime.update(move |shell, _| shell.play_album(album));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(has_text(&runtime, "Couldn't play this album."));
}

#[test]
fn the_grid_and_the_list_share_one_control() {
    let (mut runtime, _, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    let control = require_fixture(found(&runtime, LAYOUT));
    assert_eq!(control.rect[3].to_bits(), 36.0_f32.to_bits());
    assert!((control.radius - control.rect[3] / 2.0).abs() <= TOLERANCE);

    click(&mut runtime, LIST_BUTTON);
    settle(&mut runtime);
    let row = require_fixture(found(&runtime, "album-0")).rect;
    let list = require_fixture(found(&runtime, "album-list")).rect;
    assert_eq!(row[3].to_bits(), 60.0_f32.to_bits());
    assert!((row[2] - list[2]).abs() <= TOLERANCE, "{row:?} {list:?}");
}
