use std::io;
use std::time::Duration;

use rune::{CloseResponse, QuitResponse, Tx, task};

use super::{SaveJob, Shell};

pub(super) const QUIT_SAVE_TIMEOUT: Duration = Duration::from_secs(2);
const FINAL_SAVE_TASK: &str = "loom-final-save";
const CLOSE_TIMEOUT_TASK: &str = "loom-close-timeout";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Closing {
    #[default]
    Open,
    Saving,
    Closed,
}

pub(super) fn on_close_request(shell: &mut Shell, _: &mut Tx) -> CloseResponse {
    shell.close_requested()
}

pub(super) fn on_quit_request(shell: &mut Shell, _: &mut Tx) -> QuitResponse {
    match shell.close_requested() {
        CloseResponse::Close => QuitResponse::Quit,
        CloseResponse::Defer => QuitResponse::Defer,
    }
}

impl Shell {
    pub(super) fn close_requested(&mut self) -> CloseResponse {
        match self.closing {
            Closing::Closed => return CloseResponse::Close,
            Closing::Saving => return CloseResponse::Defer,
            Closing::Open => {}
        }
        let Some(save) = self.save.take() else {
            self.closing = Closing::Closed;
            return CloseResponse::Close;
        };
        match self.start_final_save(save) {
            Ok(()) => {
                self.closing = Closing::Saving;
                CloseResponse::Defer
            }
            Err(error) => {
                tracing::error!(%error, "could not start the final save; closing without it");
                self.closing = Closing::Closed;
                CloseResponse::Close
            }
        }
    }

    fn start_final_save(&self, save: SaveJob) -> io::Result<()> {
        let timeout = self.handle.clone();
        task::spawn_after(CLOSE_TIMEOUT_TASK, QUIT_SAVE_TIMEOUT, move || {
            timeout.update(Self::finish_closing);
        })?;
        let saved = self.handle.clone();
        task::spawn(FINAL_SAVE_TASK, move || {
            save();
            saved.update(Self::finish_closing);
        })
    }

    fn finish_closing(&mut self, tx: &mut Tx) {
        if self.closing == Closing::Closed {
            return;
        }
        tracing::info!("closing the window after the final save or its timeout");
        self.closing = Closing::Closed;
        tx.quit();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use loom_domain::WindowMaterial;
    use rune::{CloseResponse, Env, QuitReason, QuitResponse, Runtime, Shell as RuneShell};

    use super::{Closing, QUIT_SAVE_TIMEOUT, Shell};
    use crate::shell::{INITIAL_SIZE, SaveJob, app};

    const FRAME_STEP: f64 = 1.0 / 60.0;
    const POLL_INTERVAL: Duration = Duration::from_millis(5);
    const PRE_RELEASE_SETTLE: Duration = Duration::from_millis(100);
    const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
    const EARLY_QUIT_DEADLINE: Duration = Duration::from_millis(500);
    const TIMEOUT_SLACK: Duration = Duration::from_secs(1);
    const LATE_SAVE_SETTLE: Duration = Duration::from_millis(200);

    struct SlowSave {
        job: SaveJob,
        started: mpsc::Receiver<()>,
        release: mpsc::Sender<()>,
        finished: mpsc::Receiver<()>,
    }

    fn slow_save() -> SlowSave {
        let (started_tx, started) = mpsc::channel::<()>();
        let (release, release_rx) = mpsc::channel::<()>();
        let (finished_tx, finished) = mpsc::channel::<()>();
        let job: SaveJob = Box::new(move || {
            started_tx.send(()).unwrap_or(());
            release_rx.recv().unwrap_or(());
            finished_tx.send(()).unwrap_or(());
        });
        SlowSave {
            job,
            started,
            release,
            finished,
        }
    }

    fn runtime(material: WindowMaterial, save: Option<SaveJob>) -> Runtime<Shell> {
        app(material, save).headless_runtime(INITIAL_SIZE, Env::default())
    }

    fn wait_for_shell_request(
        runtime: &mut Runtime<Shell>,
        deadline: Duration,
    ) -> Option<RuneShell> {
        let until = Instant::now() + deadline;
        while Instant::now() < until {
            runtime.frame(FRAME_STEP);
            if let Some(request) = runtime.take_shell_request() {
                return Some(request);
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        None
    }

    fn settle_without_shell_request(runtime: &mut Runtime<Shell>, span: Duration) -> bool {
        let until = Instant::now() + span;
        while Instant::now() < until {
            runtime.frame(FRAME_STEP);
            if runtime.take_shell_request().is_some() {
                return false;
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        true
    }

    #[test]
    fn closing_with_nothing_to_save_closes_at_once() {
        let mut runtime = runtime(WindowMaterial::Opaque, None);
        runtime.frame(0.0);
        assert_eq!(runtime.request_close(), CloseResponse::Close);
        assert!(runtime.window_closed());
    }

    #[test]
    fn closing_during_a_slow_save_is_deferred_until_it_finishes() {
        let slow = slow_save();
        let mut runtime = runtime(WindowMaterial::Opaque, Some(slow.job));
        runtime.frame(0.0);
        let started_at = Instant::now();
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(!runtime.window_closed());
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(!runtime.window_closed());

        assert!(
            slow.started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job started"
        );
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert!(
            settle_without_shell_request(&mut runtime, PRE_RELEASE_SETTLE),
            "nothing quits before the save is released"
        );
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert!(!runtime.window_closed());

        assert!(slow.release.send(()).is_ok());
        assert!(
            slow.finished.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job finished"
        );
        assert_eq!(
            wait_for_shell_request(&mut runtime, EARLY_QUIT_DEADLINE),
            Some(RuneShell::Quit)
        );
        assert!(
            started_at.elapsed() < QUIT_SAVE_TIMEOUT,
            "the save quits before the timeout"
        );
        assert_eq!(runtime.state.closing, Closing::Closed);
    }

    #[test]
    fn a_save_that_never_ends_quits_on_the_timeout() {
        let slow = slow_save();
        let mut runtime = runtime(WindowMaterial::Opaque, Some(slow.job));
        runtime.frame(0.0);
        let started = Instant::now();
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(
            slow.started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job started"
        );
        let request = wait_for_shell_request(&mut runtime, QUIT_SAVE_TIMEOUT + TIMEOUT_SLACK);
        let elapsed = started.elapsed();
        assert_eq!(request, Some(RuneShell::Quit));
        assert!(
            elapsed >= QUIT_SAVE_TIMEOUT,
            "the timeout waits before quitting"
        );
        assert!(
            elapsed <= QUIT_SAVE_TIMEOUT + TIMEOUT_SLACK,
            "the timeout quits soon after it expires"
        );
        assert_eq!(runtime.state.closing, Closing::Closed);

        assert!(slow.release.send(()).is_ok());
        assert!(slow.finished.recv_timeout(SIGNAL_DEADLINE).is_ok());
        assert!(settle_without_shell_request(&mut runtime, LATE_SAVE_SETTLE));
    }

    #[test]
    fn quit_request_goes_through_the_same_save_guard() {
        let mut idle = runtime(WindowMaterial::Opaque, None);
        idle.frame(0.0);
        assert_eq!(idle.request_quit(QuitReason::User), QuitResponse::Quit);
        assert!(idle.quitted());

        let slow = slow_save();
        let mut saving = runtime(WindowMaterial::Opaque, Some(slow.job));
        saving.frame(0.0);
        let started_at = Instant::now();
        assert_eq!(saving.request_quit(QuitReason::User), QuitResponse::Defer);
        assert!(!saving.quitted());
        assert!(
            slow.started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job started"
        );
        assert_eq!(saving.request_close(), CloseResponse::Defer);
        assert!(
            settle_without_shell_request(&mut saving, PRE_RELEASE_SETTLE),
            "nothing quits before the save is released"
        );
        assert_eq!(saving.state.closing, Closing::Saving);
        assert!(!saving.quitted());

        assert!(slow.release.send(()).is_ok());
        assert!(
            slow.finished.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job finished"
        );
        assert_eq!(
            wait_for_shell_request(&mut saving, EARLY_QUIT_DEADLINE),
            Some(RuneShell::Quit)
        );
        assert!(
            started_at.elapsed() < QUIT_SAVE_TIMEOUT,
            "the save quits before the timeout"
        );
    }

    #[test]
    fn a_save_finishing_after_the_timeout_does_not_finish_twice() {
        let slow = slow_save();
        let mut runtime = runtime(WindowMaterial::Opaque, Some(slow.job));
        runtime.frame(0.0);
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(
            slow.started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
            "the save job started"
        );
        assert_eq!(
            wait_for_shell_request(&mut runtime, QUIT_SAVE_TIMEOUT + TIMEOUT_SLACK),
            Some(RuneShell::Quit)
        );
        assert_eq!(runtime.state.closing, Closing::Closed);

        assert!(slow.release.send(()).is_ok());
        assert!(slow.finished.recv_timeout(SIGNAL_DEADLINE).is_ok());
        assert!(
            settle_without_shell_request(&mut runtime, LATE_SAVE_SETTLE),
            "a late save does not quit again"
        );
        assert_eq!(runtime.state.closing, Closing::Closed);
    }
}
