use loom_domain::{ArtistId, Settings, StartView, Theme, WindowMaterial};
use rune::Runtime;

use super::ArtistGrid;
use crate::CoverArea;
use crate::fixtures::FAKE_ARTISTS;
use crate::fixtures::FakeLibrary;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, settle};
use crate::shell::{Browser, Shell};

const FRAME: f64 = 1.0 / 60.0;
const SETTLE_FRAMES: f64 = 0.5;
const WHEEL_X: f32 = 600.0;
const WHEEL_Y: f32 = 400.0;
const TILE_PREFIX: &str = "artist-tile";
const TITLE_BAR_ROOT: &str = "title-bar-root";
const SECOND_ARTIST: usize = 1;

fn albums_settings() -> Settings {
    Settings {
        start_view: StartView::Albums,
        theme: Theme::Light,
        window_material: WindowMaterial::Opaque,
        ..Settings::default()
    }
}

fn open_artists(
    library: FakeLibrary,
) -> Option<(
    Runtime<Shell>,
    std::sync::Arc<crate::background::manual::ManualExecutor>,
)> {
    let (mut runtime, executor, _connector) = open_library(library, albums_settings())?;
    click(&mut runtime, LibraryView::Artists.entry_id());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    Some((runtime, executor))
}

fn browser(runtime: &Runtime<Shell>) -> Option<&Browser> {
    runtime.state.browser()
}

fn artists(runtime: &Runtime<Shell>) -> Option<&ArtistGrid> {
    Some(&browser(runtime)?.artists)
}

fn opened_artist(runtime: &Runtime<Shell>) -> Option<ArtistId> {
    Some(browser(runtime)?.artist.as_ref()?.artist.clone())
}

fn scroll_y(runtime: &Runtime<Shell>, key: &str) -> f64 {
    runtime.scroll_offset_f64(key).map_or(0.0, |(_, y)| y)
}

const ARTIST_GRID_AREA: &str = "artist-grid";
const WIDE_VIEW: (f32, f32) = (1280.0, 800.0);
const NARROW_VIEW: (f32, f32) = (760.0, 800.0);
const SHORT_VIEW: (f32, f32) = (760.0, 480.0);
const WIDE_COLUMNS: &str = "-5-";
const NARROW_COLUMNS: &str = "-3-";

fn row_keys(runtime: &Runtime<Shell>) -> Vec<String> {
    let mut keys: Vec<_> = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.key)
        .filter(|key| key.starts_with("artist-grid-row-"))
        .collect();
    keys.sort();
    keys.dedup();
    keys
}

fn tile_rect(runtime: &Runtime<Shell>, index: usize) -> Option<[f32; 4]> {
    runtime
        .presented(&format!("{TILE_PREFIX}-{index}"))
        .map(|(rect, _)| rect)
}

#[test]
fn lists_every_artist_on_the_server() {
    let Some((runtime, _executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let shown = artists(&runtime).map(|grid| grid.artists.len());
    assert_eq!(shown, Some(FAKE_ARTISTS));
}

#[test]
fn clicking_an_artist_opens_their_page() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &format!("{TILE_PREFIX}-{SECOND_ARTIST}"));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        opened_artist(&runtime),
        ArtistId::try_from(format!("artist-{SECOND_ARTIST}")).ok()
    );
}

#[test]
fn says_so_when_the_server_cannot_list_artists() {
    let library = FakeLibrary::default();
    library.set_offline(true);
    let Some((runtime, _executor)) = open_artists(library) else {
        unreachable!("the test setup is available");
    };
    let status = artists(&runtime).and_then(ArtistGrid::status);
    assert_eq!(status, Some(super::FAILED_LABEL));
}

#[test]
fn returning_to_the_artist_grid_restores_its_scroll() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(key) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Artists))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    runtime.wheel(WHEEL_X, WHEEL_Y, -120.0);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0, "the artist grid scrolled");

    let Some(artist) = ArtistId::try_from(format!("artist-{SECOND_ARTIST}")).ok() else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(opened_artist(&runtime).is_some());

    click(&mut runtime, TITLE_BAR_ROOT);
    settle(&mut runtime);
    assert!(opened_artist(&runtime).is_none());
    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "the scroll is restored on the first frame"
    );
    runtime.frame(1.0);
    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "the restore does not glide"
    );
}

#[test]
fn leaving_the_artists_view_hides_its_cover_area() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(page) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Artists))
        .map(|page| page.id.value())
    else {
        unreachable!("the test setup is available");
    };
    let area = CoverArea::owned(ARTIST_GRID_AREA, page);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(area)),
        "the grid shows its cover area"
    );
    click(&mut runtime, &format!("{TILE_PREFIX}-0"));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(area)),
        "the artist page hides the grid covers"
    );
    click(&mut runtime, TITLE_BAR_ROOT);
    settle(&mut runtime);
    assert!(
        browser(&runtime).is_some_and(|browser| browser.covers.shows(area)),
        "returning to the grid restores its cover area"
    );
    click(&mut runtime, LibraryView::Favorites.entry_id());
    settle(&mut runtime);
    assert!(
        !browser(&runtime).is_some_and(|browser| browser.covers.shows(area)),
        "another library view hides the grid covers"
    );
}

#[test]
fn the_artist_grid_changes_its_column_count_on_resize() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport(WIDE_VIEW, 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let wide_keys = row_keys(&runtime);
    assert!(
        wide_keys.iter().all(|key| key.contains(WIDE_COLUMNS)),
        "the wide rows are keyed with their column count: {wide_keys:?}"
    );
    let (first, fourth) = (require_tile(&runtime, 0), require_tile(&runtime, 4));
    assert_eq!(first[1], fourth[1], "five columns share the first row");
    assert!(
        require_tile(&runtime, 5)[1] > first[1],
        "the sixth tile starts the second row"
    );

    runtime.set_viewport(NARROW_VIEW, 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let narrow_keys = row_keys(&runtime);
    assert_ne!(wide_keys, narrow_keys);
    assert!(
        narrow_keys.iter().all(|key| key.contains(NARROW_COLUMNS)),
        "the narrow rows are keyed with their column count: {narrow_keys:?}"
    );
    let first = require_tile(&runtime, 0);
    assert_eq!(
        first[1],
        require_tile(&runtime, 2)[1],
        "three columns share the first row"
    );
    assert!(
        require_tile(&runtime, 3)[1] > first[1],
        "the fourth tile starts the second row"
    );
}

#[test]
fn reloading_the_artists_requests_new_covers_without_losing_scroll() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let Some(key) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Artists))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    runtime.wheel(WHEEL_X, WHEEL_Y, -120.0);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0);
    let before = row_keys(&runtime);
    assert_ne!(before.len(), 0);

    forget_artists(&mut runtime, FAKE_ARTISTS - 1..FAKE_ARTISTS);
    runtime.update(|shell, _| shell.load_artists());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after = row_keys(&runtime);
    assert_ne!(before, after, "the refreshed rows carry a new revision");

    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "a refresh keeps the grid scroll position"
    );
}

#[test]
fn choosing_a_music_folder_reloads_the_artist_grid_without_losing_scroll() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::with_music_folders()) else {
        unreachable!("the test setup is available");
    };
    let Some(key) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Artists))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    let Some(folder) =
        browser(&runtime).and_then(|browser| browser.folders.choices().first().cloned())
    else {
        unreachable!("the test setup is available");
    };
    runtime.wheel(WHEEL_X, WHEEL_Y, -120.0);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    let saved = scroll_y(&runtime, &key);
    assert!(saved > 0.0);
    let before = row_keys(&runtime);

    forget_artists(&mut runtime, FAKE_ARTISTS - 1..FAKE_ARTISTS);
    runtime.update(move |shell, _| shell.choose_music_folder(Some(folder.id)));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after = row_keys(&runtime);
    assert_ne!(before, after, "the folder change reloads the artist rows");
    assert_eq!(
        scroll_y(&runtime, &key),
        saved,
        "a folder change keeps the grid scroll position"
    );
}

fn forget_artists(runtime: &mut Runtime<Shell>, forgotten: std::ops::Range<usize>) {
    runtime.update(move |shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.artists.artists.drain(forgotten);
        }
    });
}

#[test]
fn the_same_artists_are_not_drawn_again() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    let before = row_keys(&runtime);
    assert_ne!(before.len(), 0);

    runtime.update(|shell, _| shell.load_artists());
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(row_keys(&runtime), before);
}

#[test]
fn new_artists_above_do_not_move_the_ones_being_looked_at() {
    let Some((mut runtime, executor)) = open_artists(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport(SHORT_VIEW, 1.0);
    settle(&mut runtime);
    let Some(key) = browser(&runtime)
        .and_then(|browser| browser.view_page(LibraryView::Artists))
        .map(|page| page.scroll.key().to_owned())
    else {
        unreachable!("the test setup is available");
    };
    let Some(rows) = artists(&runtime).and_then(|grid| grid.rows.get()) else {
        unreachable!("the rows are on screen");
    };
    runtime.update(move |shell, _| {
        if let Some(browser) = shell.browser_mut() {
            browser.artists.artists.rotate_left(rows.columns);
        }
    });
    settle(&mut runtime);
    runtime.wheel(WHEEL_X, WHEEL_Y, -60.0);
    runtime.frame(FRAME);
    runtime.frame(SETTLE_FRAMES);
    let before = scroll_y(&runtime, &key);
    assert!(before > 0.0);

    runtime.update(|shell, _| shell.load_artists());
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let moved = scroll_y(&runtime, &key) - before;
    assert!(
        (moved - f64::from(rows.height)).abs() < 1.0,
        "moved {moved}"
    );
}

fn require_tile(runtime: &Runtime<Shell>, index: usize) -> [f32; 4] {
    let Some(rect) = tile_rect(runtime, index) else {
        unreachable!("the artist tile is visible");
    };
    rect
}
