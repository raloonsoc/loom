use loom_domain::{ExplicitStatus, ReleaseType};
use rune::{ElementInfo, Env, Runtime};

use super::header::apply_detail;
use super::{FIRST_ALBUM, Opened, details, top};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::test_support::{
    albums_settings, click, open_album_page, open_library, pump, require_fixture, settle,
};

const TITLE: &str = "album-title";
const PLAY: &str = "album-play";
const FIRST_ROW: &str = "album-track-0";
const BACK: &str = "title-bar-root";
const PICTURE: &str = "page-picture";
const PAGE_LEFT: f32 = 240.0;
const TITLE_BAR_BOTTOM: f32 = 52.0;
const SHORT_TITLE: &str = "Blue";
const THREE_LINE_TITLE: &str =
    "The Rise and Fall of Ziggy Stardust and the Spiders from Mars and Everyone Else";
const ENDLESS_TITLE: &str = "When the Pawn Hits the Conflicts He Thinks Like a King What He Knows Throws the Blows When He Goes to the Fight and He'll Win the Whole Thing 'Fore He Enters the Ring There's No Body to Batter When Your Mind Is Your Might";
const NARROW_WINDOW: (f32, f32) = (900.0, 700.0);
const MOST_LINES: f32 = 3.0;
const TOLERANCE: f32 = 1.0;

fn open() -> Opened {
    require_fixture(open_album_page(FakeLibrary::default(), FIRST_ALBUM))
}

fn named(title: &str) -> Opened {
    let (mut runtime, executor, connector) = open();
    apply_detail(&mut runtime, &executor, &connector, |detail| {
        title.clone_into(&mut detail.album.name);
    });
    (runtime, executor, connector)
}

fn found(runtime: &Runtime<Shell>, key: &str) -> Option<ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn shows(runtime: &Runtime<Shell>, words: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(words))
}

#[test]
fn the_title_leads_the_page_over_the_picture() {
    let (runtime, _, _) = named(SHORT_TITLE);
    let title = require_fixture(found(&runtime, TITLE)).rect;
    let picture = require_fixture(found(&runtime, PICTURE)).rect;
    let first_row = require_fixture(top(&runtime, FIRST_ROW));

    assert!(title[0] < PAGE_LEFT + 60.0, "{title:?}");
    assert!(title[3] > 70.0, "the title is huge: {title:?}");
    assert!(title[1] > TITLE_BAR_BOTTOM, "{title:?}");
    assert!(title[1] + title[3] < picture[1] + picture[3], "{title:?}");
    assert!(title[1] + title[3] < first_row);
    assert!(!shows(&runtime, "ALBUM"));
}

#[test]
fn a_long_title_stays_whole_between_the_title_bar_and_the_details() {
    for window in [None, Some(NARROW_WINDOW)] {
        let (mut runtime, _, _) = named(THREE_LINE_TITLE);
        if let Some(size) = window {
            runtime.set_viewport(size, Env::default().scale);
            settle(&mut runtime);
        }
        let title = require_fixture(found(&runtime, TITLE)).rect;
        let play = require_fixture(found(&runtime, PLAY)).rect;
        assert!(title[1] > TITLE_BAR_BOTTOM, "{window:?}: {title:?}");
        assert!(title[1] + title[3] < play[1], "{window:?}: {title:?}");
        assert!(
            title[0] + title[2] <= window.map_or(1280.0, |size| size.0),
            "{title:?}"
        );
    }
}

#[test]
fn a_title_without_end_stops_after_three_lines_and_can_be_read_whole() {
    let (runtime, _, _) = named(ENDLESS_TITLE);
    let endless = require_fixture(found(&runtime, TITLE));
    let (three, _, _) = named(THREE_LINE_TITLE);
    let three = require_fixture(found(&three, TITLE)).rect;
    assert!(
        endless.rect[3] <= three[3] + TOLERANCE,
        "{MOST_LINES}: {:?} {three:?}",
        endless.rect
    );
}

#[test]
fn an_album_without_a_cover_has_a_lower_header() {
    let (pictured, _, _) = open();
    let (mut plain, executor, connector) = open();
    apply_detail(&mut plain, &executor, &connector, |detail| {
        detail.album.cover_art = None;
    });
    let title = require_fixture(found(&plain, TITLE)).rect;
    assert!(title[1] > TITLE_BAR_BOTTOM, "{title:?}");
    let plain_row = require_fixture(top(&plain, FIRST_ROW));
    let pictured_row = require_fixture(top(&pictured, FIRST_ROW));
    assert!(
        plain_row + 60.0 < pictured_row,
        "{plain_row} {pictured_row}"
    );
}

#[test]
fn only_a_release_that_is_not_a_plain_album_says_what_it_is() {
    let (mut runtime, executor, connector) = open();
    for (types, expected) in [
        (vec![], None),
        (vec![ReleaseType::Album], None),
        (vec![ReleaseType::Ep], Some("EP · ")),
        (vec![ReleaseType::Album, ReleaseType::Live], Some("Live · ")),
    ] {
        apply_detail(&mut runtime, &executor, &connector, |detail| {
            detail.album.metadata.release_types.clone_from(&types);
            detail.album.year = Some(1971);
        });
        let details = details(&runtime);
        let first = expected.unwrap_or_default();
        assert!(details.starts_with(&format!("{first}1971")), "{details}");
    }
}

#[test]
fn the_explicit_mark_sits_in_the_line_of_the_details() {
    let (mut runtime, executor, connector) = open();
    apply_detail(&mut runtime, &executor, &connector, |detail| {
        detail.album.metadata.explicit_status = ExplicitStatus::Explicit;
    });
    let badge = require_fixture(found(&runtime, "album-explicit")).rect;
    let title = require_fixture(found(&runtime, TITLE)).rect;
    let play = require_fixture(found(&runtime, PLAY)).rect;
    assert!(badge[1] >= title[1] + title[3], "{badge:?} {title:?}");
    assert!(badge[1] + badge[3] <= play[1], "{badge:?} {play:?}");
}

#[test]
fn the_way_back_names_the_place_it_returns_to() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    click(&mut runtime, FIRST_ALBUM);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        require_fixture(found(&runtime, BACK)).label.as_deref(),
        Some("Back to Albums")
    );

    let artist = require_fixture(loom_domain::ArtistId::try_from("artist-0").ok());
    runtime.update(|shell, _| {
        shell.close_details();
        shell.open_artist(artist);
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let album = require_fixture(loom_domain::AlbumId::try_from(FIRST_ALBUM).ok());
    runtime.update(|shell, _| shell.open_album(album));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        require_fixture(found(&runtime, BACK)).label.as_deref(),
        Some("Back to Artist 0")
    );
    click(&mut runtime, BACK);
    settle(&mut runtime);
    let browser = require_fixture(runtime.state.browser());
    assert!(browser.album.is_none());
    assert!(browser.artist.is_some());
}
