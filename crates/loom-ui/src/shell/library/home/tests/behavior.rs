use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use jiff::tz::TimeZone;
use loom_domain::{CoverArtId, HomeShelf, ServerId, Settings};
use loom_subsonic::AlbumListType;
use rune::Runtime;

use super::{home_browser, shelf_len};
use crate::ServerConnector;
use crate::background::manual::ManualExecutor;
use crate::cover_cache::CoverArea;
use crate::fixtures::{FakeConnector, FakeLibrary, saved_server};
use crate::shell::Shell;
use crate::shell::album_tile::COLUMN_GAP;
use crate::shell::page_heading::HEADING_BOTTOM;
use crate::shell::screen::Page;
use crate::shell::sidebar::LibraryView;
use crate::shell::test_support::{
    click, library_runtime, open_library, pump, require_fixture, settle,
};
use crate::shell::title_bar::{BREADCRUMB_ROOT_ID, REFRESH_ID};

use super::super::load;
use super::super::render::{
    GREETING_SECTION_KEY, LEAD_SECTION_KEY, MADE_FOR_YOU_SECTION_KEY, ON_THIS_DAY_SECTION_KEY,
    SECTION_GAP, shelf_section_key,
};
use super::super::row_arrows::Direction;
use super::super::shelves::{DiscoveryShelf, HomeRow};

const SCROLL_EPSILON: f64 = 1.0;
const HORIZONTAL_WHEEL: f32 = -240.0;
const DIAGONAL_VERTICAL_LEAK: f32 = -30.0;
const VERTICAL_SCROLL_TRIGGER: f32 = -120.0;
const WHEEL_POINT_OFFSET_X: f32 = 40.0;
const WHEEL_POINT_OFFSET_Y: f32 = 20.0;
const DAYS_IN_REFRESH_JUMP: u64 = 2;
const SECONDS_PER_DAY: u64 = 86_400;

fn page_scroll_key(runtime: &Runtime<Shell>) -> String {
    let page = require_fixture(home_browser(runtime).view_page(LibraryView::Home));
    page.scroll.key().to_owned()
}

fn scroll_pair(runtime: &Runtime<Shell>, key: &str) -> (f64, f64) {
    require_fixture(runtime.scroll_offset_f64(key))
}

#[test]
fn a_horizontal_gesture_over_a_shelf_does_not_move_the_page_vertically() {
    let library = FakeLibrary::with_albums(40);
    let (mut runtime, executor, _) = require_fixture(open_library(library, Settings::default()));
    let row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let tile_key = "home-recently-added-0";
    runtime.update(|_, tx| tx.scroll_into_view(tile_key.to_owned()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let row_key = row.row_id();
    let before_row = scroll_pair(&runtime, row_key);
    let page_key = page_scroll_key(&runtime);
    let before_page = scroll_pair(&runtime, &page_key);
    let (rect, _) = require_fixture(runtime.presented(tile_key));
    let x = rect[0] + WHEEL_POINT_OFFSET_X;
    let y = rect[1] + WHEEL_POINT_OFFSET_Y;

    runtime.wheel_began();
    runtime.wheel_xy(x, y, HORIZONTAL_WHEEL, 0.0);
    runtime.wheel_ended();
    settle(&mut runtime);
    pump(&mut runtime, &executor);

    let after_row = scroll_pair(&runtime, row_key);
    let after_page = scroll_pair(&runtime, &page_key);
    assert!(
        (after_row.0 - before_row.0).abs() > SCROLL_EPSILON,
        "horizontal gesture scrolls the shelf row: {before_row:?} -> {after_row:?}"
    );
    assert!(
        (after_page.1 - before_page.1).abs() < SCROLL_EPSILON,
        "page must not move vertically on horizontal gesture: {before_page:?} -> {after_page:?}"
    );

    runtime.wheel_began();
    runtime.wheel_xy(x, y, HORIZONTAL_WHEEL, DIAGONAL_VERTICAL_LEAK);
    runtime.wheel_ended();
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let diagonal_page = scroll_pair(&runtime, &page_key);
    assert!(
        (diagonal_page.1 - after_page.1).abs() < SCROLL_EPSILON,
        "dominant horizontal gesture keeps page y fixed: {after_page:?} -> {diagonal_page:?}"
    );

    runtime.wheel(x, y, VERTICAL_SCROLL_TRIGGER);
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let vertical_page = scroll_pair(&runtime, &page_key);
    assert!(
        (vertical_page.1 - diagonal_page.1).abs() > SCROLL_EPSILON,
        "plain vertical wheel over the shelf chains to the page: {diagonal_page:?} -> {vertical_page:?}"
    );
}

#[test]
fn an_arrow_pages_by_the_visible_covers() {
    let library = FakeLibrary::with_albums(40);
    let (mut runtime, executor, _) = require_fixture(open_library(library, Settings::default()));
    let home_row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let row_key = home_row.row_id();
    let next_key = Direction::Next.key(home_row);
    let previous_key = Direction::Previous.key(home_row);

    runtime.update(|_, tx| tx.scroll_into_view(next_key.clone()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let metrics = home_browser(&runtime).home.row_metrics[home_row.index()];
    assert!(
        metrics.width > 0.0,
        "viewport width is measured: {metrics:?}"
    );
    assert!(metrics.max > metrics.width, "shelf overflows horizontally");
    let initial = scroll_pair(&runtime, row_key).0;

    click(&mut runtime, &next_key);
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let after_next = scroll_pair(&runtime, row_key).0;
    assert!(
        (after_next - initial - f64::from(metrics.width + COLUMN_GAP)).abs() < SCROLL_EPSILON,
        "next arrow pages past the visible width {} (got {initial} -> {after_next})",
        metrics.width
    );

    click(&mut runtime, &previous_key);
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let after_previous = scroll_pair(&runtime, row_key).0;
    assert!(
        (after_previous - initial).abs() < SCROLL_EPSILON,
        "previous arrow pages back: {after_next} -> {after_previous}"
    );
}

const ENABLED_ARROW_OPACITY: f64 = 1.0;
const DISABLED_ARROW_OPACITY: f64 = 0.35;
const LIVE_SCROLL_STEP: f32 = 40.0;
const SCROLLED_START_X: f32 = 200.0;
const WIDE_WINDOW: (f32, f32) = (1300.0, 800.0);
const NARROW_WINDOW: (f32, f32) = (760.0, 800.0);

fn arrow_opacity(runtime: &Runtime<Shell>, key: &str) -> f64 {
    let (_, opacity) = require_fixture(runtime.presented(key));
    f64::from(opacity)
}

#[test]
fn horizontal_scroll_without_arrow_change_does_not_rebuild_the_view() {
    const SCROLL_FRAMES: usize = 10;
    const FRAME_DT: f64 = 1.0 / 60.0;
    let step_frames = |runtime: &mut Runtime<Shell>| {
        for _ in 0..SCROLL_FRAMES {
            runtime.frame(FRAME_DT);
        }
    };
    let library = FakeLibrary::with_albums(40);
    let (mut runtime, executor, _) = require_fixture(open_library(library, Settings::default()));
    let home_row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let row_key = home_row.row_id();
    let next_key = Direction::Next.key(home_row);
    let previous_key = Direction::Previous.key(home_row);

    runtime.update_if(|_, tx| {
        tx.scroll_into_view(next_key.clone());
        false
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    runtime.update_if(move |_, tx| {
        tx.scroll_to_instant(row_key, SCROLLED_START_X, 0.0);
        false
    });
    step_frames(&mut runtime);

    let max_x = require_fixture(runtime.scroll_max_f64(row_key)).0;
    let offset_x = scroll_pair(&runtime, row_key).0;
    assert!(
        offset_x > 0.0 && offset_x < max_x - 200.0,
        "mid-row scroll {offset_x} of {max_x}"
    );
    assert!(
        (arrow_opacity(&runtime, &previous_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON
    );
    assert!((arrow_opacity(&runtime, &next_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);

    runtime.check_live_only(false);
    let commits_before = runtime.present_view_commits();
    for step in [2.0_f32, 3.0, 4.0, 5.0] {
        let x = SCROLLED_START_X + LIVE_SCROLL_STEP * step;
        runtime.update_if(move |_, tx| {
            tx.scroll_to_instant(row_key, x, 0.0);
            false
        });
        step_frames(&mut runtime);
    }
    assert_eq!(
        runtime.present_view_commits(),
        commits_before,
        "horizontal scrolling with unchanged arrow states must not rebuild the view"
    );
    assert!(
        (arrow_opacity(&runtime, &previous_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON
    );
    assert!((arrow_opacity(&runtime, &next_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);

    runtime.update_if(move |_, tx| {
        tx.scroll_to_instant(row_key, 0.0, 0.0);
        false
    });
    step_frames(&mut runtime);
    assert!(
        (arrow_opacity(&runtime, &previous_key) - DISABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON,
        "returning to the start disables the previous arrow"
    );
    assert!(
        runtime.present_view_commits() > commits_before,
        "changing an arrow enabled state commits the view"
    );
}

#[test]
fn arrows_page_and_enable_correctly_after_a_window_resize() {
    let library = FakeLibrary::with_albums(40);
    let (mut runtime, executor, _) = require_fixture(open_library(library, Settings::default()));
    let home_row = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded);
    let row_key = home_row.row_id();
    let next_key = Direction::Next.key(home_row);
    let previous_key = Direction::Previous.key(home_row);

    runtime.update(|_, tx| tx.scroll_into_view(next_key.clone()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert!(
        (arrow_opacity(&runtime, &previous_key) - DISABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON
    );
    assert!((arrow_opacity(&runtime, &next_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);
    click(&mut runtime, &previous_key);
    settle(&mut runtime);
    assert!(scroll_pair(&runtime, row_key).0.abs() < SCROLL_EPSILON);

    let narrow_initial_width = home_browser(&runtime).home.row_metrics[home_row.index()].width;
    runtime.set_viewport(WIDE_WINDOW, 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let wide_metrics = home_browser(&runtime).home.row_metrics[home_row.index()];
    let wide_width = wide_metrics.width;
    assert!(wide_width > narrow_initial_width && wide_width < wide_metrics.max);

    click(&mut runtime, &next_key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after_wide_next = scroll_pair(&runtime, row_key).0;
    assert!(
        (after_wide_next - f64::from(wide_width + COLUMN_GAP)).abs() < SCROLL_EPSILON,
        "after widening, next pages by the new visible width {wide_width}: got {after_wide_next}"
    );
    assert!(
        (arrow_opacity(&runtime, &previous_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON
    );
    assert!((arrow_opacity(&runtime, &next_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);

    runtime.set_viewport(NARROW_WINDOW, 1.0);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let narrow_width = home_browser(&runtime).home.row_metrics[home_row.index()].width;
    assert!(narrow_width > 0.0 && narrow_width < wide_width);
    assert!(
        after_wide_next + f64::from(narrow_width)
            < runtime.scroll_max_f64(row_key).map_or(0.0, |m| m.0)
    );

    runtime.update(|_, tx| tx.scroll_into_view(next_key.clone()));
    settle(&mut runtime);
    click(&mut runtime, &next_key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after_narrow_next = scroll_pair(&runtime, row_key).0;
    assert!(
        (after_narrow_next - after_wide_next - f64::from(narrow_width + COLUMN_GAP)).abs()
            < SCROLL_EPSILON,
        "after narrowing, next pages by the narrower visible width {narrow_width}: {after_wide_next} -> {after_narrow_next}"
    );

    let max_x = home_browser(&runtime).home.row_metrics[home_row.index()].max;
    runtime.update(move |_, tx| tx.scroll_to_instant(row_key, max_x, 0.0));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!((arrow_opacity(&runtime, &next_key) - DISABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);

    click(&mut runtime, &next_key);
    settle(&mut runtime);
    assert!((scroll_pair(&runtime, row_key).0 - f64::from(max_x)).abs() < SCROLL_EPSILON);

    click(&mut runtime, &previous_key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let after_end_previous = scroll_pair(&runtime, row_key).0;
    assert!(
        (after_end_previous - f64::from(max_x - narrow_width - COLUMN_GAP)).abs() < SCROLL_EPSILON,
        "previous pages back from the end by the visible width"
    );
    assert!((arrow_opacity(&runtime, &next_key) - ENABLED_ARROW_OPACITY).abs() < SCROLL_EPSILON);
}

fn assert_uniform_section_gaps(library: FakeLibrary) {
    let (runtime, _, _) = require_fixture(open_library(library, Settings::default()));
    let mut keys = vec![
        GREETING_SECTION_KEY.to_owned(),
        LEAD_SECTION_KEY.to_owned(),
        MADE_FOR_YOU_SECTION_KEY.to_owned(),
        ON_THIS_DAY_SECTION_KEY.to_owned(),
    ];
    for shelf in DiscoveryShelf::ALL {
        keys.push(shelf_section_key(shelf));
    }
    let rects: Vec<(String, [f32; 4])> = keys
        .into_iter()
        .filter_map(|key| {
            let rect = runtime.presented(&key).map(|(rect, _)| rect)?;
            Some((key, rect))
        })
        .collect();
    assert!(rects.len() >= 4, "several sections render: {rects:?}");
    for (key, rect) in &rects {
        assert!(rect[3] > 0.0, "rendered section {key} has positive height");
    }
    for (position, pair) in rects.windows(2).enumerate() {
        let Some((_, first)) = pair.first() else {
            continue;
        };
        let Some((second_key, second)) = pair.get(1) else {
            continue;
        };
        let gap = second[1] - (first[1] + first[3]);
        let expected = if position == 0 {
            HEADING_BOTTOM
        } else {
            SECTION_GAP
        };
        assert!(
            (gap - expected).abs() < 1.5,
            "gap before {second_key} is {expected}, got {gap}; rects: {rects:?}"
        );
    }
}

#[test]
fn a_section_without_data_leaves_no_gap() {
    assert_uniform_section_gaps(FakeLibrary::default());
    assert_uniform_section_gaps(FakeLibrary::without_last_fm());
    assert_uniform_section_gaps(FakeLibrary::failing_lists(
        HomeShelf::ALL
            .into_iter()
            .filter(|kind| matches!(kind, HomeShelf::RecentlyAdded | HomeShelf::Starred))
            .map(AlbumListType::from)
            .collect(),
    ));
}

fn open_two_server_test(
    server_one_library: FakeLibrary,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let connector_one = Arc::new(FakeConnector::with_library(server_one_library));
    let connection: Arc<dyn ServerConnector> = connector_one.clone();
    let (mut runtime, executor) = require_fixture(library_runtime(connection, Settings::default()));
    executor.hold(load::HOME_SHELF_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(home_browser(&runtime).home.shelves.is_empty());
    (runtime, executor, connector_one)
}

fn switch_to_second_server(runtime: &mut Runtime<Shell>, library: FakeLibrary) -> ServerId {
    let connector_two = FakeConnector::with_library(library);
    let server = require_fixture(saved_server().ok());
    let Ok(mut session) = connector_two.resume(server) else {
        unreachable!("the second server session is available");
    };
    let Ok(second_id) = ServerId::try_from("server-two") else {
        unreachable!("valid second server id");
    };
    session.server.id = second_id.clone();
    runtime.update(move |shell, _| {
        crate::shell::library::open_session(
            shell,
            session,
            Page::Library(LibraryView::Home),
            SystemTime::now(),
        );
    });
    second_id
}

#[test]
fn a_late_reply_after_switching_server_is_dropped() {
    let (mut runtime, executor, _connector_one) = open_two_server_test(FakeLibrary::with_albums(2));
    let all_lists = HomeShelf::ALL.map(AlbumListType::from).to_vec();
    let server_two_id =
        switch_to_second_server(&mut runtime, FakeLibrary::failing_lists(all_lists));
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(home_browser(&runtime).home.server, server_two_id);
    for kind in HomeShelf::ALL {
        assert_eq!(
            shelf_len(&runtime, kind),
            None,
            "late reply from previous server must not populate {kind:?}"
        );
    }
    assert!(home_browser(&runtime).home.featured.is_none());
}

#[test]
fn a_detached_in_flight_reply_cannot_touch_a_different_server_browser() {
    let (mut runtime, executor, _connector_one) = open_two_server_test(FakeLibrary::with_albums(2));
    runtime.update(|shell, _| {
        if let Some(browser) = shell.browser_mut() {
            for task in browser.home.loading.drain(..) {
                task.detach();
            }
        }
    });
    let all_lists = HomeShelf::ALL.map(AlbumListType::from).to_vec();
    let server_two_id =
        switch_to_second_server(&mut runtime, FakeLibrary::failing_lists(all_lists));
    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(home_browser(&runtime).home.server, server_two_id);
    for kind in HomeShelf::ALL {
        assert_eq!(
            shelf_len(&runtime, kind),
            None,
            "detached reply from previous server must be rejected by owner check for {kind:?}"
        );
    }
}

#[test]
fn shelf_covers_use_their_own_cover_area_and_are_forgotten_off_screen() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let owner = home_browser(&runtime).id;
    let mut areas = Vec::new();
    for shelf in DiscoveryShelf::ALL {
        let area = CoverArea::owned(shelf.tile_prefix(), owner.value());
        let ids: Vec<CoverArtId> = if let Some(source) = shelf.source() {
            home_browser(&runtime)
                .home
                .shelves
                .get(&source)
                .into_iter()
                .flatten()
                .filter_map(|album| album.cover_art.clone())
                .collect()
        } else {
            home_browser(&runtime)
                .home
                .rediscover
                .iter()
                .filter_map(|album| album.cover_art.clone())
                .collect()
        };
        assert_ne!(ids.len(), 0);
        assert!(
            home_browser(&runtime).covers.shows(area),
            "area {area:?} shows"
        );
        for id in &ids {
            assert!(
                home_browser(&runtime).covers.shows_cover(area, id),
                "area {area:?} covers {id:?}"
            );
        }
        areas.push((area, ids));
    }
    let distinct: HashSet<CoverArea> = areas.iter().map(|(area, _)| *area).collect();
    assert_eq!(distinct.len(), areas.len(), "each shelf has its own area");

    runtime.update(|shell, tx| shell.show_view(LibraryView::Albums, tx));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    for (area, ids) in areas {
        assert!(!home_browser(&runtime).covers.shows(area));
        for id in ids {
            assert!(!home_browser(&runtime).covers.shows_cover(area, &id));
        }
    }
}

#[test]
fn scroll_is_restored_on_going_back() {
    const ROW_X: f32 = 120.0;
    let library = FakeLibrary::with_albums(40);
    let (mut runtime, executor, _) = require_fixture(open_library(library, Settings::default()));
    let tile_key = "home-recently-added-2";
    runtime.update(|_, tx| tx.scroll_into_view(tile_key.to_owned()));
    settle(&mut runtime);
    pump(&mut runtime, &executor);

    let row_key = HomeRow::Shelf(DiscoveryShelf::RecentlyAdded).row_id();
    let row_for_scroll = row_key.to_owned();
    runtime.update(move |_, tx| {
        tx.scroll_to_instant(row_for_scroll, ROW_X, 0.0);
    });
    settle(&mut runtime);
    pump(&mut runtime, &executor);

    let page_key = page_scroll_key(&runtime);
    let (x_before, _) = scroll_pair(&runtime, row_key);
    let (_, y_before) = scroll_pair(&runtime, &page_key);
    assert!((x_before - f64::from(ROW_X)).abs() < SCROLL_EPSILON);
    assert!(y_before > 100.0);

    click(&mut runtime, tile_key);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(home_browser(&runtime).album.is_some());

    click(&mut runtime, BREADCRUMB_ROOT_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(home_browser(&runtime).album.is_none());
    let (x_after, y_after) = (
        scroll_pair(&runtime, row_key).0,
        scroll_pair(&runtime, &page_key).1,
    );
    assert!(
        (y_after - y_before).abs() < SCROLL_EPSILON,
        "vertical scroll restored on going back: {y_before} -> {y_after}"
    );
    assert!(
        (x_after - x_before).abs() < SCROLL_EPSILON,
        "horizontal row scroll restored on going back: {x_before} -> {x_after}"
    );
}

#[test]
fn refresh_updates_the_date_caption() {
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), Settings::default()));
    let initial_caption = home_browser(&runtime).home_caption.clone();
    let next_now = SystemTime::now() + Duration::from_secs(DAYS_IN_REFRESH_JUMP * SECONDS_PER_DAY);
    let expected_caption = super::super::super::caption::home_caption(next_now, TimeZone::system());
    assert!(expected_caption.is_some());
    assert_ne!(initial_caption, expected_caption);

    runtime.set_wall_time(next_now);
    click(&mut runtime, REFRESH_ID);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(home_browser(&runtime).home_caption, expected_caption);
}
