use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use loom_domain::{ContrastPreference, HomeShelf, Settings};
use loom_subsonic::AlbumListType;
use rune::{ElementInfo, Image, Runtime};

use super::{home_browser, shelf_album_ids};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::tile_width;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const HEADING: &str = "page-heading";
const LEAD: &str = "home-section-lead";
const FEATURED: &str = "home-section-featured";
const RECENT: &str = "home-section-recent";
const CARD_COLORS: &str = "home-featured-colors";
const TITLE_BAR_BOTTOM: f32 = 52.0;
const ABOVE_THE_HEADING: f32 = 12.0;
const PAGE_PADDING: f32 = 40.0;
const RECENT_ALBUMS: usize = 6;
const WIDE: (f32, f32) = (1440.0, 900.0);
const NARROW: (f32, f32) = (900.0, 900.0);
const TOLERANCE: f32 = 0.6;
const DAY: Duration = Duration::from_hours(24);

fn found(runtime: &Runtime<Shell>, key: &str) -> Option<ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    require_fixture(found(runtime, key)).rect
}

fn says(runtime: &Runtime<Shell>, words: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(words))
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() <= TOLERANCE
}

fn opened(library: FakeLibrary, size: (f32, f32)) -> Opened {
    let mut home = require_fixture(open_library(library, Settings::default()));
    home.0.set_viewport(size, 1.0);
    pump(&mut home.0, &home.1);
    settle(&mut home.0);
    home
}

fn without(lists: &[HomeShelf]) -> FakeLibrary {
    FakeLibrary::failing_lists(lists.iter().copied().map(AlbumListType::from).collect())
}

#[test]
fn the_greeting_starts_close_to_the_title_bar_that_only_says_the_day() {
    let (runtime, _, _) = opened(FakeLibrary::default(), WIDE);
    let heading = rect(&runtime, HEADING);

    assert!(near(heading[1], TITLE_BAR_BOTTOM + ABOVE_THE_HEADING));
    let day = home_browser(&runtime).home_caption.clone();
    assert!(day.is_some_and(|day| says(&runtime, &day)));
    assert!(!says(&runtime, "Home"));
}

#[test]
fn the_albums_to_jump_back_to_sit_beside_the_featured_one_when_they_fit() {
    let (mut runtime, executor, _) = opened(FakeLibrary::with_albums(40), WIDE);
    let featured = rect(&runtime, FEATURED);
    let recent = rect(&runtime, RECENT);
    assert!(near(recent[1], featured[1]), "{recent:?} {featured:?}");
    assert!(near(recent[3], featured[3]), "{recent:?} {featured:?}");
    assert!(recent[0] > featured[0] + featured[2]);
    let last = format!("home-recent-{}", RECENT_ALBUMS - 1);
    assert!(found(&runtime, &last).is_some());
    assert!(found(&runtime, &format!("home-recent-{RECENT_ALBUMS}")).is_none());

    runtime.set_viewport(NARROW, 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let featured = rect(&runtime, FEATURED);
    let recent = rect(&runtime, RECENT);
    assert!(recent[1] > featured[1] + featured[3]);
    assert!(near(recent[2], featured[2]));
    assert!(found(&runtime, &last).is_some());
}

#[test]
fn the_rows_to_jump_back_to_keep_their_identity_when_their_number_changes() {
    let (mut runtime, _, _) = opened(FakeLibrary::with_albums(40), WIDE);
    runtime.enable_key_warnings();
    for width in [700.0, WIDE.0, NARROW.0, 1200.0] {
        runtime.set_viewport((width, WIDE.1), 1.0);
        runtime.frame(0.0);
        let warnings = require_fixture(runtime.key_warnings());
        assert!(
            !warnings.iter().any(|warning| warning.contains(RECENT)),
            "{width}: {warnings:?}"
        );
    }
}

#[test]
fn a_lonely_half_of_the_lead_takes_the_whole_width() {
    let whole = |runtime: &Runtime<Shell>, key| near(rect(runtime, key)[2], rect(runtime, LEAD)[2]);
    let (runtime, _, _) = opened(without(&[HomeShelf::RecentlyPlayed]), WIDE);
    assert!(found(&runtime, RECENT).is_none());
    assert!(whole(&runtime, FEATURED));

    let (runtime, _, _) = opened(
        without(&[
            HomeShelf::Starred,
            HomeShelf::HighestRated,
            HomeShelf::Random,
        ]),
        WIDE,
    );
    assert!(found(&runtime, FEATURED).is_none());
    assert!(whole(&runtime, RECENT));
}

#[test]
fn every_row_shows_covers_as_large_as_the_ones_in_albums() {
    let (runtime, _, _) = opened(FakeLibrary::with_albums(40), WIDE);
    let page = WIDE.0 - rect(&runtime, HEADING)[0] + PAGE_PADDING;
    for key in ["home-mix-0", "home-recently-added-0"] {
        assert!(near(rect(&runtime, key)[2], tile_width(page)), "{key}");
    }
    assert!(near(
        rect(&runtime, "home-mix-0")[3],
        rect(&runtime, "home-recently-added-0")[3]
    ));
}

#[test]
fn an_arrow_leaves_a_whole_cover_at_the_start_of_the_row() {
    let (mut runtime, executor, _) = opened(FakeLibrary::with_albums(40), WIDE);
    let next = "home-row-next-2";
    runtime.update(|_, tx| tx.scroll_into_view(next));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let start = rect(&runtime, "home-row-recently-added")[0];
    click(&mut runtime, next);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let aligned = (0..12).any(|tile| {
        found(&runtime, &format!("home-recently-added-{tile}"))
            .is_some_and(|tile| near(tile.rect[0], start))
    });
    assert!(aligned);
}

#[test]
fn the_card_takes_the_colors_of_another_album_when_the_featured_one_changes() {
    let library = FakeLibrary::with_albums(40).with_full_size_covers();
    let (mut runtime, executor, _) = opened(library, WIDE);
    let look = |runtime: &Runtime<Shell>| {
        let home = &home_browser(runtime).home;
        let album = home.featured.as_ref().map(|album| album.id.clone());
        (album, home.card.image().map(|image| image.id()))
    };
    let first = look(&runtime);
    assert!(first.1.is_some());
    assert!(found(&runtime, CARD_COLORS).is_some());

    runtime.update(|shell, _| shell.reload_home_at(UNIX_EPOCH + DAY));
    for _ in 0..3 {
        pump(&mut runtime, &executor);
        settle(&mut runtime);
    }
    let second = look(&runtime);
    assert_ne!(first.0, second.0);
    assert!(second.1.is_some());
    assert_ne!(first.1, second.1);
}

#[test]
fn a_capture_waits_for_the_colors_of_the_card_and_for_every_cover() {
    let library = FakeLibrary::with_albums(40).with_full_size_covers();
    let (runtime, _, _) = opened(library, WIDE);
    let awaited: HashSet<_> = runtime
        .state
        .window_pictures()
        .iter()
        .map(Image::id)
        .collect();
    let browser = home_browser(&runtime);
    let card = require_fixture(browser.home.card.image());
    let cover = require_fixture(
        browser
            .home
            .featured_cover()
            .and_then(|cover| browser.covers.image(cover)),
    );
    assert!(awaited.contains(&card.id()));
    assert!(awaited.contains(&cover.id()));
}

#[test]
fn increased_contrast_keeps_the_featured_card_plain() {
    let settings = Settings {
        contrast: ContrastPreference::Increased,
        ..Settings::default()
    };
    let library = FakeLibrary::default().with_full_size_covers();
    let (runtime, _, _) = require_fixture(open_library(library, settings));
    assert!(found(&runtime, CARD_COLORS).is_none());
    assert!(found(&runtime, FEATURED).is_some());
    assert_ne!(shelf_album_ids(&runtime, HomeShelf::Random), []);
}

#[test]
fn a_library_without_music_says_so_instead_of_showing_a_blank_page() {
    const EMPTY: &str = "Your library has no albums yet. Add music to your server to see it here.";
    const FAILED: &str = "Couldn't load your music from the server.";
    let (runtime, _, _) = opened(FakeLibrary::with_albums(0), WIDE);
    assert!(says(&runtime, EMPTY));
    assert!(found(&runtime, LEAD).is_none());

    let (runtime, _, _) = opened(without(&HomeShelf::ALL), WIDE);
    assert!(says(&runtime, FAILED));
    assert!(!says(&runtime, EMPTY));

    let (runtime, _, _) = opened(FakeLibrary::default(), WIDE);
    assert!(!says(&runtime, EMPTY));
    assert!(!says(&runtime, FAILED));
}
