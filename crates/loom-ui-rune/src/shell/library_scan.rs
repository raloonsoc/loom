use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::Duration;

use loom_domain::{ScanPermission, ScanStatus};
use loom_subsonic::SubsonicError;

use super::Shell;
use super::library::PageId;
use crate::background::{Change, Task};

pub const SCAN_POLL_INTERVAL: Duration = Duration::from_secs(2);
const SCAN_STATUS_TASK: &str = "loom-scan-status";
const SCAN_PERMISSION_TASK: &str = "loom-scan-permission";
const SCAN_START_TASK: &str = "loom-scan-start";
const SCAN_POLL_TASK: &str = "loom-scan-poll";
const SCAN_POLL_FETCH_TASK: &str = "loom-scan-poll-fetch";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ScanEvent {
    None,
    Started,
    Finished,
}

pub struct LibraryScan {
    pub status: Option<ScanStatus>,
    pub permission: ScanPermission,
    loading_status: Option<Task>,
    loading_permission: Option<Task>,
    starting: Option<Task>,
    polling: Option<Task>,
    polling_fetch: Option<Task>,
}

impl Default for LibraryScan {
    fn default() -> Self {
        Self::new()
    }
}

impl LibraryScan {
    #[must_use]
    pub fn new() -> Self {
        Self {
            status: None,
            permission: ScanPermission::Denied,
            loading_status: None,
            loading_permission: None,
            starting: None,
            polling: None,
            polling_fetch: None,
        }
    }

    #[must_use]
    pub const fn can_start(&self) -> bool {
        matches!(self.permission, ScanPermission::Allowed)
            && matches!(self.status, Some(ScanStatus::Idle { .. }))
    }

    fn show(&mut self, status: ScanStatus) -> ScanEvent {
        let was_scanning = self.status.is_some_and(ScanStatus::is_scanning);
        self.status = Some(status);
        if status.is_scanning() {
            if was_scanning {
                ScanEvent::None
            } else {
                ScanEvent::Started
            }
        } else if was_scanning {
            ScanEvent::Finished
        } else {
            ScanEvent::None
        }
    }

    fn update_progress(&mut self, status: ScanStatus) -> ScanEvent {
        let was_scanning = self.status.is_some_and(ScanStatus::is_scanning);
        self.status = Some(status);
        if was_scanning && !status.is_scanning() {
            ScanEvent::Finished
        } else {
            ScanEvent::None
        }
    }

    fn apply_permission(&mut self, permission: Result<ScanPermission, SubsonicError>) {
        self.permission = permission.unwrap_or_else(|error| {
            tracing::debug!(%error, "could not read the user's scan permission");
            ScanPermission::Denied
        });
    }
}

impl Shell {
    pub(crate) fn load_library_scan(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let background = self.background.clone();
        let for_status = Arc::clone(&library);
        let status = background.run(
            SCAN_STATUS_TASK,
            move || for_status.scan_status(),
            move |shell, result, _| shell.apply_scan_status(owner, result),
        );
        let permission = background.run(
            SCAN_PERMISSION_TASK,
            move || library.scan_permission(),
            move |shell, result, _| shell.apply_scan_permission(owner, result),
        );
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.scan.loading_status = status.ok();
            browser.scan.loading_permission = permission.ok();
        }
    }

    pub fn start_scan(&mut self) {
        let Some((owner, library, can_start)) = self.browser().map(|browser| {
            (
                browser.id,
                Arc::clone(&browser.library),
                browser.scan.can_start(),
            )
        }) else {
            return;
        };
        if !can_start {
            return;
        }
        let background = self.background.clone();
        let scheduled = background.run(
            SCAN_START_TASK,
            move || library.start_scan(),
            move |shell, result, _| shell.apply_scan_started(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.scan.starting = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not start a library scan"),
        }
    }

    fn apply_scan_permission(
        &mut self,
        owner: PageId,
        result: Result<ScanPermission, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        browser.scan.loading_permission = None;
        browser.scan.apply_permission(result);
        Change::Visible
    }

    fn apply_scan_status(
        &mut self,
        owner: PageId,
        result: Result<ScanStatus, SubsonicError>,
    ) -> Change {
        let event = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            browser.scan.loading_status = None;
            match result {
                Ok(status) => browser.scan.show(status),
                Err(error) => {
                    tracing::debug!(%error, "the server does not report its scan status");
                    ScanEvent::None
                }
            }
        };
        self.handle_scan_event(owner, event);
        Change::Visible
    }

    fn apply_scan_started(
        &mut self,
        owner: PageId,
        result: Result<ScanStatus, SubsonicError>,
    ) -> Change {
        let event = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            browser.scan.starting = None;
            match result {
                Ok(status) => browser.scan.show(status),
                Err(error) => {
                    tracing::warn!(%error, "could not start a library scan");
                    ScanEvent::None
                }
            }
        };
        self.handle_scan_event(owner, event);
        Change::Visible
    }

    fn handle_scan_event(&mut self, owner: PageId, event: ScanEvent) {
        match event {
            ScanEvent::Started => self.start_scan_polling(owner),
            ScanEvent::Finished => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.scan.polling = None;
                    browser.scan.polling_fetch = None;
                }
                self.reload_catalog(owner);
            }
            ScanEvent::None => {}
        }
    }

    fn start_scan_polling(&mut self, owner: PageId) {
        let background = self.background.clone();
        let ticked = background.every(
            SCAN_POLL_TASK,
            SCAN_POLL_INTERVAL,
            move |shell: &mut Shell, _| {
                shell.scan_poll_tick(owner);
                ControlFlow::Continue(Change::Silent)
            },
        );
        match ticked {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.scan.polling = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not follow the library scan"),
        }
    }

    fn scan_poll_tick(&mut self, owner: PageId) {
        let Some(library) = self.browser_owned(owner).and_then(|browser| {
            let scanning = browser.scan.status.is_some_and(ScanStatus::is_scanning);
            (scanning && browser.scan.polling_fetch.is_none()).then(|| Arc::clone(&browser.library))
        }) else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            SCAN_POLL_FETCH_TASK,
            move || library.scan_status(),
            move |shell, result, _| shell.apply_scan_poll(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.scan.polling_fetch = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not follow the library scan"),
        }
    }

    fn apply_scan_poll(
        &mut self,
        owner: PageId,
        result: Result<ScanStatus, SubsonicError>,
    ) -> Change {
        let mut finished = false;
        {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            browser.scan.polling_fetch = None;
            match result {
                Ok(status) => {
                    let event = browser.scan.update_progress(status);
                    if event == ScanEvent::Finished {
                        browser.scan.polling = None;
                        finished = true;
                    }
                }
                Err(error) => {
                    tracing::warn!(%error, "could not follow the library scan");
                    browser.scan.polling = None;
                }
            }
        }
        if finished {
            self.reload_catalog(owner);
        }
        Change::Visible
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::Settings;
    use loom_domain::{ScanPermission, ScanStatus};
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
            return;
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
            return;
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
            return;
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
            return;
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
}
