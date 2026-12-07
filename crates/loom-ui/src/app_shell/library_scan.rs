use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{AppContext, Context, EventEmitter, Task};
use loom_domain::{ScanPermission, ScanStatus};
use loom_subsonic::SubsonicError;

use crate::music_library::MusicLibrary;

pub(super) const SCAN_POLL_INTERVAL: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ScanFinished;

pub(super) struct LibraryScan {
    library: Arc<dyn MusicLibrary>,
    pub(super) status: Option<ScanStatus>,
    pub(super) permission: ScanPermission,
    loading: Option<Task<()>>,
    starting: Option<Task<()>>,
    polling: Option<Task<()>>,
}

impl EventEmitter<ScanFinished> for LibraryScan {}

impl LibraryScan {
    pub(super) fn new(library: Arc<dyn MusicLibrary>, cx: &mut Context<Self>) -> Self {
        let mut scan = Self {
            library,
            status: None,
            permission: ScanPermission::Denied,
            loading: None,
            starting: None,
            polling: None,
        };
        scan.load(cx);
        scan
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let (for_status, for_permission) = (Arc::clone(&self.library), Arc::clone(&self.library));
        self.loading = Some(cx.spawn(async move |scan, cx| {
            let status = cx.background_spawn(async move { for_status.scan_status() });
            let permission = cx.background_spawn(async move { for_permission.scan_permission() });
            let (status, permission) = (status.await, permission.await);
            if scan
                .update(cx, |scan, cx| scan.finish_loading(status, permission, cx))
                .is_err()
            {
                tracing::debug!("the library scan closed before it loaded");
            }
        }));
    }

    fn finish_loading(
        &mut self,
        status: Result<ScanStatus, SubsonicError>,
        permission: Result<ScanPermission, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        self.permission = permission.unwrap_or_else(|error| {
            tracing::debug!(%error, "could not read the user's scan permission");
            ScanPermission::Denied
        });
        match status {
            Ok(status) => self.show(status, cx),
            Err(error) => tracing::debug!(%error, "the server does not report its scan status"),
        }
        cx.notify();
    }

    pub(super) const fn can_start(&self) -> bool {
        matches!(self.permission, ScanPermission::Allowed)
            && matches!(self.status, Some(ScanStatus::Idle { .. }))
    }

    pub(super) fn start(&mut self, cx: &mut Context<Self>) {
        if !self.can_start() {
            return;
        }
        let library = Arc::clone(&self.library);
        self.starting = Some(cx.spawn(async move |scan, cx| {
            let started = cx
                .background_spawn(async move { library.start_scan() })
                .await;
            if scan
                .update(cx, |scan, cx| match started {
                    Ok(status) => scan.show(status, cx),
                    Err(error) => tracing::warn!(%error, "could not start a library scan"),
                })
                .is_err()
            {
                tracing::debug!("the library scan closed before the scan started");
            }
        }));
    }

    fn show(&mut self, status: ScanStatus, cx: &mut Context<Self>) {
        let was_scanning = self.status.is_some_and(ScanStatus::is_scanning);
        self.status = Some(status);
        if status.is_scanning() {
            if !was_scanning {
                self.poll(cx);
            }
        } else if was_scanning {
            cx.emit(ScanFinished);
        }
        cx.notify();
    }

    fn poll(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.polling = Some(cx.spawn(async move |scan, cx| {
            loop {
                cx.background_executor().timer(SCAN_POLL_INTERVAL).await;
                let polled = Arc::clone(&library);
                let status = cx
                    .background_spawn(async move { polled.scan_status() })
                    .await;
                let finished = scan.update(cx, |scan, cx| match status {
                    Ok(status) => {
                        scan.update_progress(status, cx);
                        !status.is_scanning()
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not follow the library scan");
                        true
                    }
                });
                if finished.unwrap_or(true) {
                    return;
                }
            }
        }));
    }

    fn update_progress(&mut self, status: ScanStatus, cx: &mut Context<Self>) {
        let was_scanning = self.status.is_some_and(ScanStatus::is_scanning);
        self.status = Some(status);
        if was_scanning && !status.is_scanning() {
            cx.emit(ScanFinished);
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};
    use loom_domain::ScanStatus;

    use super::SCAN_POLL_INTERVAL;
    use crate::app_shell::Screen;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::settings::{START_SCAN_ID, SettingsSection};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, SCAN_POLLS, SCANNED_PER_POLL, click, open_shell,
        saved_server,
    };

    fn open_settings(cx: &mut TestAppContext, library: FakeLibrary) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        cx.update(|cx| {
            shell.update(cx, |shell, cx| {
                shell.open_settings(SettingsSection::Library, cx);
            });
        });
        cx.run_until_parked();
        Some(OpenedAlbum {
            window,
            shell,
            connector,
        })
    }

    fn status(cx: &TestAppContext, opened: &OpenedAlbum) -> Option<ScanStatus> {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.extras.scan.read(cx).status,
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    fn shows_start(cx: &mut TestAppContext, opened: &OpenedAlbum) -> Option<bool> {
        cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(START_SCAN_ID).is_some()
        })
        .ok()
    }

    fn wait_one_poll(cx: &mut TestAppContext) {
        cx.executor().advance_clock(SCAN_POLL_INTERVAL);
        cx.run_until_parked();
    }

    #[gpui::test]
    fn an_admin_follows_a_scan_until_the_library_refreshes(cx: &mut TestAppContext) {
        let opened = open_settings(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the settings open");
        let Some(opened) = opened else { return };
        assert_eq!(shows_start(cx, &opened), Some(true));

        assert!(click(cx, opened.window, START_SCAN_ID).is_some());
        let mut progress = vec![status(cx, &opened)];
        for _ in 0..SCAN_POLLS {
            wait_one_poll(cx);
            progress.push(status(cx, &opened));
        }
        let requests_before = opened.connector.library.album_requests().len();
        wait_one_poll(cx);

        assert_eq!(
            progress,
            (0..=SCAN_POLLS)
                .map(|poll| Some(ScanStatus::Scanning {
                    scanned: poll * SCANNED_PER_POLL
                }))
                .collect::<Vec<_>>()
        );
        assert!(matches!(
            status(cx, &opened),
            Some(ScanStatus::Idle { tracks: Some(_) })
        ));
        assert!(
            opened.connector.library.album_requests().len() > requests_before,
            "the library reloads after the scan"
        );
        assert_eq!(shows_start(cx, &opened), Some(true));
    }

    #[gpui::test]
    fn a_listener_sees_the_status_but_cannot_start_a_scan(cx: &mut TestAppContext) {
        let opened = open_settings(cx, FakeLibrary::for_a_listener());
        assert!(opened.is_some(), "the settings open");
        let Some(opened) = opened else { return };

        assert!(matches!(status(cx, &opened), Some(ScanStatus::Idle { .. })));
        assert_eq!(shows_start(cx, &opened), Some(false));
    }

    #[gpui::test]
    fn a_server_without_scan_status_hides_the_card(cx: &mut TestAppContext) {
        let opened = open_settings(cx, FakeLibrary::without_scan_status());
        assert!(opened.is_some(), "the settings open");
        let Some(opened) = opened else { return };

        assert_eq!(status(cx, &opened), None);
        assert_eq!(shows_start(cx, &opened), Some(false));
    }
}
