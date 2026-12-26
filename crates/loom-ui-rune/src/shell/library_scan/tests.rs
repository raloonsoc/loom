use loom_domain::Settings;
use loom_domain::{ScanPermission, ScanStatus};
use loom_subsonic::{ErrorCode, SubsonicError};
use rune::Runtime;

use super::SCAN_POLL_INTERVAL;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeLibrary, SCAN_POLLS, SCANNED_PER_POLL};
use crate::shell::Shell;
use crate::shell::test_support::{open_library, pump, settle};

fn status(runtime: &Runtime<Shell>) -> Option<ScanStatus> {
    runtime
        .state
        .browser()
        .and_then(|browser| browser.scan.status)
}

fn permission(runtime: &Runtime<Shell>) -> Option<ScanPermission> {
    runtime
        .state
        .browser()
        .map(|browser| browser.scan.permission)
}

fn can_start(runtime: &Runtime<Shell>) -> bool {
    runtime
        .state
        .browser()
        .is_some_and(|browser| browser.scan.can_start())
}

fn poll_once(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    executor.advance(SCAN_POLL_INTERVAL);
    runtime.frame(0.0);
    pump(runtime, executor);
    settle(runtime);
}

#[test]
fn an_admin_follows_a_scan_until_the_library_refreshes() {
    let Some((mut runtime, executor, connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    assert!(matches!(status(&runtime), Some(ScanStatus::Idle { .. })));
    assert_eq!(permission(&runtime), Some(ScanPermission::Allowed));
    assert!(can_start(&runtime));

    runtime.update(|shell, _| shell.start_scan());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let mut progress = vec![status(&runtime)];
    for _ in 0..SCAN_POLLS {
        poll_once(&mut runtime, &executor);
        progress.push(status(&runtime));
    }
    let requests_before = connector.library.album_requests().len();
    poll_once(&mut runtime, &executor);

    assert_eq!(
        progress,
        (0..=SCAN_POLLS)
            .map(|poll| Some(ScanStatus::Scanning {
                scanned: poll.saturating_mul(SCANNED_PER_POLL)
            }))
            .collect::<Vec<_>>()
    );
    assert!(matches!(
        status(&runtime),
        Some(ScanStatus::Idle { tracks: Some(_) })
    ));
    assert!(
        connector.library.album_requests().len() > requests_before,
        "the library reloads after the scan"
    );
    assert!(can_start(&runtime));
}

#[test]
fn a_listener_sees_the_status_but_cannot_start_a_scan() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::for_a_listener(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    assert!(matches!(status(&runtime), Some(ScanStatus::Idle { .. })));
    assert_eq!(permission(&runtime), Some(ScanPermission::Denied));
    assert!(!can_start(&runtime));
    runtime.update(|shell, _| shell.start_scan());
    pump(&mut runtime, &executor);
    assert!(matches!(status(&runtime), Some(ScanStatus::Idle { .. })));
}

#[test]
fn a_server_without_scan_status_hides_the_card() {
    let Some((runtime, _executor, _connector)) =
        open_library(FakeLibrary::without_scan_status(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    assert_eq!(status(&runtime), None);
    assert_eq!(permission(&runtime), Some(ScanPermission::Allowed));
    assert!(!can_start(&runtime));
}

#[test]
fn the_poll_stops_once_the_scan_finishes() {
    let Some((mut runtime, executor, connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.start_scan());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    for _ in 0..=SCAN_POLLS {
        poll_once(&mut runtime, &executor);
    }
    assert!(matches!(status(&runtime), Some(ScanStatus::Idle { .. })));
    let requests = connector.library.album_requests().len();
    poll_once(&mut runtime, &executor);
    assert_eq!(connector.library.album_requests().len(), requests);
    assert!(matches!(status(&runtime), Some(ScanStatus::Idle { .. })));
}

#[test]
fn a_poll_error_stops_following_the_scan() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, _| shell.start_scan());
    pump(&mut runtime, &executor);
    let polls = |runtime: &Runtime<Shell>| {
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.scan.polling.is_some())
    };
    assert!(polls(&runtime));
    runtime.update(|shell, _| {
        if let Some(owner) = shell.browser().map(|browser| browser.id) {
            shell.apply_scan_poll(
                owner,
                Err(SubsonicError::Server {
                    code: ErrorCode::Generic,
                    message: None,
                }),
            );
        }
    });
    assert!(!polls(&runtime));
}
