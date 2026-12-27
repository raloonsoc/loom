use rune::Env;

use super::test_support::{albums_settings, edge_fades, open_library, require_fixture, settle};
use crate::fixtures::FakeLibrary;
use crate::visual::EDGE_FADE;
use loom_domain::{Settings, StartView};

const MANY_ALBUMS: usize = 200;
const PAGE_POINT: (f32, f32) = (700.0, 400.0);
const WHEEL_DELTA: f32 = -300.0;
const CAROUSEL_KEY: &str = "home-row-recently-added";

#[test]
fn an_overflowing_album_page_fades_its_hidden_edge_and_a_fitting_one_does_not() {
    let (mut runtime, _, _) = require_fixture(open_library(
        FakeLibrary::with_albums(MANY_ALBUMS),
        albums_settings(),
    ));
    let fade = EDGE_FADE * Env::default().scale;
    assert_eq!(edge_fades(&runtime), [0.0, 0.0, 0.0, fade]);

    runtime.wheel(PAGE_POINT.0, PAGE_POINT.1, WHEEL_DELTA);
    settle(&mut runtime);
    assert_eq!(edge_fades(&runtime), [0.0, fade, 0.0, fade]);

    let (runtime, _, _) = require_fixture(open_library(FakeLibrary::default(), albums_settings()));
    assert_eq!(edge_fades(&runtime), [0.0; 4]);
}

#[test]
fn a_home_carousel_fades_the_side_with_more_albums() {
    let settings = Settings {
        start_view: StartView::Home,
        ..albums_settings()
    };
    let (mut runtime, _, _) = require_fixture(open_library(
        FakeLibrary::with_albums(MANY_ALBUMS),
        settings,
    ));
    runtime.update(|_, tx| tx.scroll_into_view(CAROUSEL_KEY.to_owned()));
    settle(&mut runtime);

    let [left, _, right, _] = edge_fades(&runtime);

    assert_eq!(left, 0.0);
    assert_eq!(right, EDGE_FADE * Env::default().scale);
}
