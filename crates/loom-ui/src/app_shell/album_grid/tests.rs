use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit as gpui;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, Entity, ScrollStrategy, TestAppContext};

use super::*;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::test_support::{FakeConnector, FakeLibrary, open_shell, saved_server};
use crate::app_shell::{AppShell, Screen};

const PAGED_ALBUM_COUNT: usize = 1_200;
const LARGE_LIBRARY: usize = 20_000;
const SCROLL_STOPS: [usize; 5] = [0, 1_000, 2_500, 1_000, 0];
const BENCHMARK_STEP_ROWS: usize = 7;
const FRAME_BUDGET: Duration = Duration::from_micros(16_667);
const P95_NUMERATOR: usize = 95;
const PERCENT: usize = 100;

fn open_library(
    cx: &mut TestAppContext,
    album_count: usize,
) -> Option<(AnyWindowHandle, Arc<FakeConnector>, Entity<AlbumGrid>)> {
    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
        album_count,
    )));
    let server = saved_server().ok()?;
    let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
    cx.run_until_parked();
    let grid = album_grid(&shell, cx)?;

    Some((window, connector, grid))
}

fn album_grid(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Entity<AlbumGrid>> {
    cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => Some(browser.grid.clone()),
        Screen::Library { .. } | Screen::Connect(_) => None,
    })
}

fn show_row(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    grid: &Entity<AlbumGrid>,
    row: usize,
) -> Option<Duration> {
    cx.read(|cx| {
        grid.read(cx)
            .scroll
            .scroll_to_item(row, ScrollStrategy::Top);
    });
    let started = Instant::now();
    cx.update_window(window, |_, window, cx| window.render_frame(cx))
        .ok()?;
    let elapsed = started.elapsed();
    cx.run_until_parked();

    Some(elapsed)
}

#[gpui::test]
fn loads_every_album_page_from_the_server(cx: &mut TestAppContext) {
    let opened = open_library(cx, PAGED_ALBUM_COUNT);
    assert!(opened.is_some(), "the library opens with an album grid");
    let Some((_window, _connector, grid)) = opened else {
        return;
    };

    let (count, load) = cx.read(|cx| {
        let grid = grid.read(cx);
        (grid.album_count(), grid.load)
    });

    assert_eq!(count, PAGED_ALBUM_COUNT);
    assert_eq!(load, AlbumLoad::Complete);
}

#[gpui::test]
fn fetches_each_cover_once_per_session(cx: &mut TestAppContext) {
    let opened = open_library(cx, LARGE_LIBRARY);
    assert!(opened.is_some(), "the library opens with an album grid");
    let Some((window, connector, grid)) = opened else {
        return;
    };

    for row in SCROLL_STOPS {
        assert!(show_row(cx, window, &grid, row).is_some());
    }

    let fetches = connector.library.cover_fetches();
    assert!(!fetches.is_empty(), "visible covers are fetched");
    assert!(
        fetches.len() < LARGE_LIBRARY,
        "only visible covers are fetched"
    );
    assert!(
        fetches.values().all(|count| *count == 1),
        "no cover is fetched twice"
    );
}

#[gpui::test]
#[ignore = "frame-time benchmark; run with `cargo test --release -- --ignored`"]
fn scrolling_twenty_thousand_albums_stays_within_the_frame_budget(cx: &mut TestAppContext) {
    let opened = open_library(cx, LARGE_LIBRARY);
    assert!(opened.is_some(), "the library opens with an album grid");
    let Some((window, _connector, grid)) = opened else {
        return;
    };
    let rows = cx.read(|cx| grid.read(cx).album_count());

    let mut frames: Vec<Duration> = (0..rows)
        .step_by(BENCHMARK_STEP_ROWS)
        .filter_map(|row| show_row(cx, window, &grid, row))
        .collect();
    frames.sort_unstable();
    let p95 = frames
        .get(frames.len() * P95_NUMERATOR / PERCENT)
        .copied()
        .unwrap_or_default();

    assert!(!frames.is_empty(), "frames were measured");
    assert!(
        p95 < FRAME_BUDGET,
        "p95 frame time {p95:?} over {} frames exceeds the {FRAME_BUDGET:?} budget",
        frames.len()
    );
}

#[gpui::test]
fn album_detail_preserves_the_grid_pixel_offset(cx: &mut TestAppContext) {
    use crate::app_shell::test_support::click;
    use crate::fixtures::captures::ALBUM_SCROLL_OFFSET;
    use gpui_kit::point;

    let Some((window, _, grid)) = open_library(cx, 40) else {
        unreachable!("the fixture library is available");
    };
    assert!(
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .is_ok()
    );
    let scroll = cx.read(|cx| grid.read(cx).scroll.0.borrow().base_handle.clone());
    let offset = point(px(0.0), px(-ALBUM_SCROLL_OFFSET));
    scroll.set_offset(offset);
    assert!(click(cx, window, card_id(5)).is_some());
    assert!(click(cx, window, "title-bar-root").is_some());
    assert!(
        cx.update_window(window, |_, window, cx| window.render_frame(cx))
            .is_ok()
    );
    assert_eq!(scroll.offset(), offset);
}

#[gpui::test]
fn all_five_sorts_display_the_order_returned_by_the_server(cx: &mut TestAppContext) {
    use super::sort::{SORT_BUTTON_ID, sort_option_id};
    use crate::app_shell::test_support::click;
    use crate::fixtures::captures::{album_order_cases, library_with_album_orders};

    let connector = Arc::new(FakeConnector::with_library(library_with_album_orders()));
    let Some(server) = saved_server().ok() else {
        unreachable!("the fixture server is available");
    };
    let Some((window, shell)) = open_shell(cx, Arc::clone(&connector), Some(server)).ok() else {
        unreachable!("the fixture library is available");
    };
    cx.run_until_parked();
    let Some(grid) = album_grid(&shell, cx) else {
        unreachable!("the album grid is available");
    };
    let cases = album_order_cases();
    for position in [1, 2, 3, 4, 0] {
        let (sort, request, order) = &cases[position];
        assert!(click(cx, window, SORT_BUTTON_ID).is_some());
        assert!(click(cx, window, sort_option_id(position)).is_some());
        assert_eq!(connector.library.album_requests().last(), Some(request));
        let displayed = cx.read(|cx| {
            grid.read(cx)
                .albums()
                .map(|album| album.id.clone())
                .collect::<Vec<_>>()
        });
        assert_eq!(
            displayed.iter().map(AsRef::as_ref).collect::<Vec<&str>>(),
            order.map(|index| format!("album-{index}")),
            "{sort:?}"
        );
    }
}
