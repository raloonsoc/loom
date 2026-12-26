use loom_domain::{ArtistId, Settings, StartView, Theme, WindowMaterial};
use rune::Runtime;

use super::ArtistGrid;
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
