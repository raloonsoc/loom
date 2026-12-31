use rune::{Env, Runtime};

use super::Shell;
use super::test_support::{open_album_page, require_fixture, settle};
use super::title_bar::TITLE_BAR_HEIGHT;
use crate::fixtures::FakeLibrary;

const ALBUM_KEY: &str = "album-0";
const FIRST_DISC: &str = "album-disc-title-1";
const SECOND_DISC: &str = "album-disc-title-2";
const SECOND_TRACK: &str = "album-track-1";
const VIEWPORT_PREFIX: &str = "page-scroll-";
const SHORT_WINDOW: (f32, f32) = (1280.0, 250.0);
const POINT: (f32, f32) = (700.0, 150.0);
const PAST_THE_TOP: f32 = 60.0;
const TOLERANCE: f32 = 1.0;

fn reissue() -> Runtime<Shell> {
    let (mut runtime, _, _) =
        require_fixture(open_album_page(FakeLibrary::with_reissues(), ALBUM_KEY));
    runtime.set_viewport(SHORT_WINDOW, Env::default().scale);
    settle(&mut runtime);
    runtime
}

fn drawn(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    let found = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key));
    require_fixture(found).rect
}

fn below_the_title_bar(runtime: &Runtime<Shell>) -> f32 {
    let found = runtime.elements().into_iter().find(|element| {
        element
            .key
            .as_deref()
            .is_some_and(|key| key.starts_with(VIEWPORT_PREFIX))
    });
    require_fixture(found).rect[1] + TITLE_BAR_HEIGHT
}

fn scroll_down(runtime: &mut Runtime<Shell>, distance: f32) {
    runtime.wheel(POINT.0, POINT.1, -distance);
    settle(runtime);
    runtime.frame(0.0);
}

#[test]
fn a_disc_title_stays_at_the_top_while_its_tracks_scroll() {
    let mut runtime = reissue();
    let top = below_the_title_bar(&runtime);
    let rest = drawn(&runtime, FIRST_DISC)[1];

    scroll_down(&mut runtime, rest - top + PAST_THE_TOP);

    let title = drawn(&runtime, FIRST_DISC);
    assert!((title[1] - top).abs() <= TOLERANCE, "{title:?} {top}");
}

#[test]
fn the_next_disc_title_pushes_the_stuck_one_away() {
    let mut runtime = reissue();
    let top = below_the_title_bar(&runtime);
    let height = drawn(&runtime, SECOND_DISC)[3];
    let rest = drawn(&runtime, SECOND_DISC)[1];

    scroll_down(&mut runtime, rest - top - height / 2.0);

    let first = drawn(&runtime, FIRST_DISC);
    let second = drawn(&runtime, SECOND_DISC);
    assert!(first[1] < top - TOLERANCE, "{first:?} {top}");
    assert!(
        (first[1] + first[3] - second[1]).abs() <= TOLERANCE,
        "{first:?} {second:?}"
    );
}

#[test]
fn revealing_a_row_leaves_it_below_the_stuck_title() {
    let mut runtime = reissue();
    let top = below_the_title_bar(&runtime);
    let row = drawn(&runtime, SECOND_TRACK);

    scroll_down(&mut runtime, row[1] - top + PAST_THE_TOP);
    assert!(drawn(&runtime, SECOND_TRACK)[1] < top);
    runtime.update(|_, tx| tx.scroll_into_view(SECOND_TRACK.to_owned()));
    settle(&mut runtime);

    let title = drawn(&runtime, FIRST_DISC);
    let row = drawn(&runtime, SECOND_TRACK);
    assert!(
        row[1] >= title[1] + title[3] - TOLERANCE,
        "{title:?} {row:?}"
    );
}
