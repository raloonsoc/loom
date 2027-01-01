use std::sync::{Arc, Mutex, PoisonError};

use loom_cache::Database;
use loom_domain::{MotionPreference, Settings, SidebarMode};
use rune::{ElementInfo, Key, KeyPlatform, Mods, Runtime};

use super::super::rail::{COMPACT_WIDTH, SIDEBAR_WIDTH, TOGGLE_SIDEBAR_ID};
use super::super::{LibraryView, SEARCH_BUTTON_ID, SETTINGS_ENTRY_ID, SIDEBAR_ID};
use super::{press, shown_page};
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::chrome::{EDGE_GAP, page_left};
use crate::shell::playlist_shelf::{NEW_PLAYLIST_ID, entry_id};
use crate::shell::test_support::{
    albums_settings, click, manual_runtime, open_library, pump, require_fixture,
    reset_view_renders, settle, view_renders,
};
use crate::shell::title_bar::{TRAFFIC_LIGHT_X, TRAFFIC_LIGHTS_WIDTH};
use crate::shell::{Page, Shell, Startup};
use crate::{ServerConnector, SettingsStore};

const PAGE_AREA: &str = "page-area";
const PAGE_PADDING: f32 = 40.0;
const ALBUMS: usize = 40;
const FIRST_TILE: &str = "album-0";
const FRAME: f64 = 1.0 / 60.0;
const HALFWAY_FRAMES: usize = 3;
const SLIDE_FRAMES: usize = 30;
const TOLERANCE: f32 = 1.0;

fn open(settings: Settings) -> Runtime<Shell> {
    let (mut runtime, _executor, _connector) =
        require_fixture(open_library(FakeLibrary::with_albums(ALBUMS), settings));
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.frame(0.0);
    runtime
}

fn compact() -> Settings {
    Settings {
        sidebar: SidebarMode::Compact,
        ..albums_settings()
    }
}

fn element(runtime: &Runtime<Shell>, key: &str) -> ElementInfo {
    require_fixture(
        runtime
            .elements()
            .into_iter()
            .find(|element| element.key.as_deref() == Some(key)),
    )
}

fn width(runtime: &Runtime<Shell>, key: &str) -> f32 {
    element(runtime, key).rect[2]
}

fn left(runtime: &Runtime<Shell>, key: &str) -> f32 {
    element(runtime, key).rect[0]
}

fn sidebar_texts(runtime: &Runtime<Shell>) -> Vec<String> {
    let edge = left(runtime, SIDEBAR_ID) + width(runtime, SIDEBAR_ID);
    let top = element(runtime, SIDEBAR_ID).rect[1];
    runtime
        .elements()
        .into_iter()
        .filter(|element| !element.exiting && element.rect[0] < edge && element.rect[1] > top)
        .filter(|element| element.visible[3] > 0.0)
        .filter_map(|element| element.text)
        .collect()
}

fn first_row_edge(runtime: &Runtime<Shell>) -> f32 {
    let top = element(runtime, FIRST_TILE).rect[1];
    runtime
        .elements()
        .into_iter()
        .filter(|element| {
            element.key.as_deref().is_some_and(|key| {
                key.strip_prefix("album-")
                    .is_some_and(|index| index.parse::<usize>().is_ok())
            })
        })
        .filter(|element| (element.rect[1] - top).abs() < TOLERANCE)
        .map(|element| element.rect[0] + element.rect[2])
        .fold(0.0, f32::max)
}

fn assert_close(actual: f32, expected: f32) {
    assert!(
        (actual - expected).abs() <= TOLERANCE,
        "{actual} is not {expected}"
    );
}

#[test]
fn the_button_and_its_shortcut_collapse_and_expand_the_sidebar() {
    let mut runtime = open(albums_settings());
    assert_close(width(&runtime, SIDEBAR_ID), SIDEBAR_WIDTH);

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    settle(&mut runtime);
    assert_close(width(&runtime, SIDEBAR_ID), COMPACT_WIDTH);
    let beside = page_left(SidebarMode::Compact);
    assert_close(left(&runtime, PAGE_AREA), beside);
    assert_close(left(&runtime, "title-bar-main"), beside);

    press(
        &mut runtime,
        Key::Command('b'),
        Mods {
            cmd: true,
            ..Mods::default()
        },
    );
    settle(&mut runtime);
    assert_close(width(&runtime, SIDEBAR_ID), SIDEBAR_WIDTH);
    assert_close(left(&runtime, PAGE_AREA), page_left(SidebarMode::Expanded));
}

#[test]
fn the_rail_shows_no_labels_and_names_every_icon() {
    let mut runtime = open(compact());

    assert_eq!(sidebar_texts(&runtime), Vec::<String>::new());
    let first_playlist = entry_id(0);
    for (key, name) in [
        (SEARCH_BUTTON_ID, "Search music"),
        (LibraryView::Artists.entry_id(), "Artists"),
        (SETTINGS_ENTRY_ID, "Settings"),
        (first_playlist.as_str(), "Playlist 0"),
    ] {
        let element = element(&runtime, key);
        assert_eq!(element.label.as_deref(), Some(name));
        assert!(
            element.help.is_some_and(|help| help.starts_with(name)),
            "{name} has a tooltip"
        );
    }

    click(&mut runtime, LibraryView::Artists.entry_id());
    assert_eq!(
        shown_page(&runtime),
        Some(Page::Library(LibraryView::Artists))
    );
}

#[test]
fn the_expanded_sidebar_keeps_its_labels_without_tooltips() {
    let runtime = open(albums_settings());

    let texts = sidebar_texts(&runtime);
    for label in ["Library", "Artists", "Playlists", "Playlist 0", "Settings"] {
        assert!(texts.iter().any(|text| text == label), "{label} is shown");
    }
    assert_eq!(
        element(&runtime, LibraryView::Artists.entry_id()).help,
        None
    );
}

#[test]
fn rail_icons_are_centred() {
    let runtime = open(compact());
    let middle = EDGE_GAP + COMPACT_WIDTH / 2.0;

    for key in [
        "sidebar-search-slot",
        "sidebar-artists-slot",
        "sidebar-settings-slot",
        "sidebar-playlist-0-slot",
    ] {
        let rect = element(&runtime, key).rect;
        assert_close(rect[0] + rect[2] / 2.0, middle);
    }
}

#[test]
fn the_macos_window_buttons_line_up_with_the_rail() {
    let runtime = open(compact());
    let [entry_left, _, entry_width, _] = element(&runtime, LibraryView::Artists.entry_id()).rect;

    assert_close(TRAFFIC_LIGHT_X, entry_left);
    assert_close(TRAFFIC_LIGHTS_WIDTH, entry_width);
}

#[test]
fn the_album_grid_takes_the_freed_width() {
    let mut runtime = open(albums_settings());
    let right = crate::shell::INITIAL_SIZE.0 - PAGE_PADDING;
    assert_close(first_row_edge(&runtime), right);

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    settle(&mut runtime);

    assert_close(first_row_edge(&runtime), right);
    assert_close(
        left(&runtime, FIRST_TILE),
        page_left(SidebarMode::Compact) + PAGE_PADDING,
    );
}

#[test]
fn collapsing_slides_without_laying_the_grid_out_on_every_frame() {
    let mut runtime = open(albums_settings());
    let resting = width(&runtime, FIRST_TILE);

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    reset_view_renders();
    let first = width(&runtime, FIRST_TILE);
    for _ in 0..HALFWAY_FRAMES {
        runtime.frame(FRAME);
        assert_close(width(&runtime, FIRST_TILE), first);
    }
    let halfway = width(&runtime, SIDEBAR_ID);
    for _ in 0..SLIDE_FRAMES {
        runtime.frame(FRAME);
    }

    assert!((first - resting).abs() > TOLERANCE, "the grid is laid out");
    assert!(
        halfway < SIDEBAR_WIDTH - TOLERANCE && halfway > COMPACT_WIDTH + TOLERANCE,
        "the sidebar slides: {halfway}"
    );
    assert_close(width(&runtime, SIDEBAR_ID), COMPACT_WIDTH);
    assert_eq!(view_renders(), 0, "the slide does not rebuild the view");
}

#[test]
fn with_reduced_motion_the_sidebar_collapses_at_once() {
    let mut runtime = open(Settings {
        motion: MotionPreference::Reduced,
        ..albums_settings()
    });

    click(&mut runtime, TOGGLE_SIDEBAR_ID);

    assert_close(width(&runtime, SIDEBAR_ID), COMPACT_WIDTH);
}

#[test]
fn collapsing_drops_the_playlist_being_named() {
    let mut runtime = open(albums_settings());
    click(&mut runtime, NEW_PLAYLIST_ID);
    let naming = |runtime: &Runtime<Shell>| {
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.playlist_shelf.naming)
    };
    assert!(naming(&runtime));

    click(&mut runtime, TOGGLE_SIDEBAR_ID);
    settle(&mut runtime);

    assert!(!naming(&runtime));
    assert!(runtime.find(NEW_PLAYLIST_ID).is_none());
}

fn start_with(store: &Arc<Mutex<Database>>) -> Runtime<Shell> {
    let settings = store
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .settings();
    let startup = Startup {
        saved_server: saved_server().ok(),
        settings: require_fixture(settings.ok()),
        output_device: None,
        updater: None,
        media: None,
    };
    let connector: Arc<dyn ServerConnector> =
        Arc::new(FakeConnector::with_library(FakeLibrary::default()));
    let store: Arc<dyn SettingsStore> = Arc::<Mutex<Database>>::clone(store);
    let (mut runtime, executor) = manual_runtime(startup, connector, store);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    runtime.update(Shell::toggle_sidebar);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    runtime
}

#[test]
fn loom_opens_with_the_sidebar_as_it_was_left() {
    let store = Arc::new(Mutex::new(require_fixture(Database::open_in_memory().ok())));

    let collapsed = start_with(&store);
    assert_close(width(&collapsed, SIDEBAR_ID), COMPACT_WIDTH);
    drop(collapsed);

    let reopened = start_with(&store);
    assert_close(width(&reopened, SIDEBAR_ID), SIDEBAR_WIDTH);
}
