use loom_domain::ArtistId;
use rune::{Image, Runtime};

use super::super::ArtistState;
use super::super::sections::portrait;
use super::{ARTIST, artist_settings, browser, open_library, page, require_fixture};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;

const STANDARD_SIDE: u32 = 400;
const LARGE_SIDE: u32 = 1200;
const OPENING_FRAMES: usize = 8;

fn shown_side(runtime: &Runtime<Shell>) -> Option<u32> {
    let ArtistState::Ready(detail) = &page(runtime)?.state else {
        return None;
    };
    portrait(browser(runtime)?, detail)
        .and_then(Image::size)
        .map(|[width, _]| width)
}

#[test]
fn an_artist_shows_the_portrait_and_ends_with_the_large_one() {
    let library = FakeLibrary::default().with_full_size_covers();
    let (mut runtime, executor, _) = require_fixture(open_library(library, artist_settings()));
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    let mut sides = Vec::new();
    for _ in 0..OPENING_FRAMES {
        executor.run_pending();
        runtime.frame(0.0);
        let side = shown_side(&runtime);
        assert!(side.is_some() || sides.is_empty(), "after {sides:?}");
        sides.extend(side);
    }
    assert_eq!(sides.last(), Some(&LARGE_SIDE), "{sides:?}");
    assert!(
        sides
            .iter()
            .all(|side| [STANDARD_SIDE, LARGE_SIDE].contains(side))
    );
}
