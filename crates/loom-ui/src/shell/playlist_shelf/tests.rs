use loom_domain::Settings;
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{NEW_PLAYLIST_ID, NEW_PLAYLIST_NAME_ID, entry_id};
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::immersive::Immersion;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};

const NEW_PLAYLIST: usize = 2;
const RING_EXTENT: f32 = 4.0;
const PLAYLISTS_SCROLL: &str = "sidebar-playlists-scroll";
const SEARCH_BUTTON: &str = "sidebar-search";
const LIBRARY_LABEL: &str = "Library";
const PLAYLISTS_LABEL: &str = "Playlists";

mod mosaic;

fn open_default() -> (
    Runtime<Shell>,
    std::sync::Arc<crate::background::manual::ManualExecutor>,
    std::sync::Arc<crate::fixtures::FakeConnector>,
) {
    require_fixture(open_library(FakeLibrary::default(), Settings::default()))
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn type_text(runtime: &mut Runtime<Shell>, text: &str) {
    runtime.key(KeyEvent {
        key: Key::Text(text.to_owned()),
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn shelf(runtime: &Runtime<Shell>) -> Option<&super::PlaylistShelf> {
    runtime
        .state
        .browser()
        .map(|browser| &browser.playlist_shelf)
}

fn stored_names(runtime: &Runtime<Shell>) -> Vec<String> {
    if let Some(browser) = runtime.state.browser() {
        browser
            .playlists
            .entries
            .iter()
            .map(|playlist| playlist.name.clone())
            .collect()
    } else {
        Vec::new()
    }
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    require_fixture(runtime.presented(key)).0
}

fn label_left(runtime: &Runtime<Shell>, label: &str) -> f32 {
    require_fixture(
        runtime
            .elements()
            .into_iter()
            .find(|element| element.text.as_deref() == Some(label)),
    )
    .rect[0]
}

#[test]
fn the_focus_rings_of_the_shelf_stay_inside_its_scroll_container() {
    let (mut runtime, _, _) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    settle(&mut runtime);
    let [left, top, width, height] = rect(&runtime, PLAYLISTS_SCROLL);
    for key in [NEW_PLAYLIST_NAME_ID, NEW_PLAYLIST_ID] {
        let [x, y, w, h] = rect(&runtime, key);
        assert!(x - left >= RING_EXTENT, "{key} left");
        assert!(y - top >= RING_EXTENT, "{key} top");
        assert!(left + width - x - w >= RING_EXTENT, "{key} right");
        assert!(top + height - y - h >= RING_EXTENT, "{key} bottom");
    }
}

#[test]
fn the_shelf_stays_in_line_with_the_rest_of_the_sidebar() {
    let (runtime, _, _) = open_default();
    let [search_left, _, search_width, _] = rect(&runtime, SEARCH_BUTTON);
    let [entry_left, _, entry_width, _] = rect(&runtime, &entry_id(0));
    assert!((entry_left - search_left).abs() < f32::EPSILON);
    assert!((entry_width - search_width).abs() < f32::EPSILON);
    assert!(
        (label_left(&runtime, PLAYLISTS_LABEL) - label_left(&runtime, LIBRARY_LABEL)).abs()
            < f32::EPSILON
    );
}

#[test]
fn pressing_enter_in_the_naming_field_creates_the_playlist() {
    let (mut runtime, executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.naming));
    assert_eq!(runtime.presented_focus_key(), Some(NEW_PLAYLIST_NAME_ID));

    type_text(&mut runtime, "Road trip");
    press(&mut runtime, Key::Enter);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert!(stored_names(&runtime).contains(&"Road trip".to_owned()));
    assert!(runtime.find(&entry_id(NEW_PLAYLIST)).is_some());
    let opened = runtime
        .state
        .browser()
        .and_then(|browser| browser.playlist.as_ref())
        .map(|page| page.title.clone());
    assert_eq!(opened, Some(Some("Road trip".to_owned())));
}

#[test]
fn escape_cancels_naming_without_creating_a_playlist() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "Nope");

    press(&mut runtime, Key::Escape);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.playlist.is_none())
    );
    assert!(runtime.find(NEW_PLAYLIST_NAME_ID).is_none());
}

#[test]
fn leaving_the_field_cancels_naming() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "Blurred");

    click(&mut runtime, LibraryView::Albums.entry_id());

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert!(shelf(&runtime).is_some_and(|shelf| shelf.new_name.text.is_empty()));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
}

#[test]
fn an_empty_name_does_not_create_a_playlist() {
    let (mut runtime, _executor, _connector) = open_default();
    click(&mut runtime, NEW_PLAYLIST_ID);
    runtime.frame(0.0);
    type_text(&mut runtime, "   ");

    press(&mut runtime, Key::Enter);

    assert!(shelf(&runtime).is_some_and(|shelf| !shelf.naming));
    assert_eq!(stored_names(&runtime), vec!["Playlist 0", "Playlist 1"]);
}

thread_local! {
    static SHELF_SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(true) };
    static IMMERSION: std::cell::Cell<Immersion> = const {
        std::cell::Cell::new(Immersion { shown: 0.0, backdrop: false, moving: false })
    };
}

fn shelf_view(shell: &Shell, cx: &mut rune::Cx<Shell>) -> rune::El {
    let theme = shell.theme_for(cx);
    if SHELF_SHOWN.with(std::cell::Cell::get) {
        rune::col().size(800.0, 600.0).child(super::render(
            shell,
            &theme,
            cx.env().scale,
            IMMERSION.with(std::cell::Cell::get),
        ))
    } else {
        rune::col().size(800.0, 600.0)
    }
}

fn shelf_runtime() -> (
    Runtime<Shell>,
    std::sync::Arc<crate::background::manual::ManualExecutor>,
    std::sync::Arc<crate::fixtures::FakeConnector>,
) {
    let connector = std::sync::Arc::new(crate::fixtures::FakeConnector::with_library(
        FakeLibrary::default().with_playlist_covers(),
    ));
    let executor = std::sync::Arc::new(crate::background::manual::ManualExecutor::new());
    let app = crate::shell::app_with_view(
        crate::shell::Startup {
            saved_server: Some(require_fixture(crate::fixtures::saved_server().ok())),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        std::sync::Arc::clone(&connector) as std::sync::Arc<dyn crate::ServerConnector>,
        std::sync::Arc::new(crate::fixtures::MemorySettings::default()),
        std::sync::Arc::clone(&executor) as std::sync::Arc<dyn crate::Executor>,
        shelf_view,
    );
    let mut runtime = app.headless_runtime((800.0, 600.0), rune::Env::default());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

#[test]
fn the_shelf_uses_a_cover_area_owned_by_the_browser() {
    SHELF_SHOWN.with(|shown| shown.set(true));
    let (mut runtime, _executor, connector) = shelf_runtime();
    let area = {
        let browser = require_fixture(runtime.state.browser());
        let area = crate::CoverArea::owned(super::COVER_AREA, browser.id.value());
        assert!(browser.covers.shows(area), "the shelf shows its cover area");
        for detail in connector.library.stored_playlists() {
            if let Some(cover) = detail.playlist.cover_art {
                assert!(
                    browser.covers.shows_cover(area, &cover),
                    "the playlist cover {cover} belongs to the shelf area"
                );
            }
        }
        area
    };

    SHELF_SHOWN.with(|shown| shown.set(false));
    runtime.update(|_, _| {});
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "the shelf hides its cover area when it unmounts"
    );
}

fn count_colors(runtime: &Runtime<Shell>) -> Vec<Option<rune::Color>> {
    runtime
        .elements()
        .into_iter()
        .filter(|element| {
            element
                .text
                .as_deref()
                .is_some_and(|text| text.ends_with(super::SONG_PLURAL))
        })
        .map(|element| element.text_color)
        .collect()
}

#[test]
fn the_selected_playlist_count_stays_readable_over_the_backdrop() {
    let (mut runtime, _executor, _connector) = shelf_runtime();
    let palette = runtime
        .state
        .active_theme(true, crate::ContrastLevel::Standard)
        .palette;
    let select_first = |shell: &mut Shell| {
        let first = shell
            .browser()
            .and_then(|browser| browser.playlists.entries.first())
            .map(|playlist| playlist.id.clone());
        if let Some(browser) = shell.browser_mut() {
            browser.playlist_shelf.selected = first;
        }
    };
    runtime.update(move |shell, _| select_first(shell));
    settle(&mut runtime);
    let resting = count_colors(&runtime);

    IMMERSION.with(|immersion| {
        immersion.set(Immersion {
            shown: 1.0,
            backdrop: true,
            moving: false,
        });
    });
    runtime.update(|_, _| {});
    settle(&mut runtime);
    let immersed = count_colors(&runtime);

    let muted = Some(palette.muted_text.into());
    assert_eq!(resting, [muted, muted]);
    assert_eq!(immersed, [Some(palette.text.into()), muted]);
}
