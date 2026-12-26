use std::io;
use std::time::Duration;

use rune::{CloseResponse, QuitResponse, Tx};

use super::{SaveJob, Shell};
use crate::background::Change;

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

    fn start_final_save(&mut self, save: SaveJob) -> io::Result<()> {
        self.background
            .run(FINAL_SAVE_TASK, save, |shell, (), tx| {
                shell.finish_closing(tx)
            })?
            .detach();
        self.close_timeout = self
            .background
            .after(CLOSE_TIMEOUT_TASK, QUIT_SAVE_TIMEOUT, Self::finish_closing)
            .inspect_err(|error| {
                tracing::error!(%error, "could not limit the final save; closing when it ends");
            })
            .ok();
        Ok(())
    }

    fn finish_closing(&mut self, tx: &mut Tx) -> Change {
        if self.closing == Closing::Closed {
            return Change::Silent;
        }
        tracing::info!("closing the window after the final save or its timeout");
        self.close_timeout = None;
        self.closing = Closing::Closed;
        tx.quit();
        Change::Silent
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc;
    use std::time::Duration;

    use loom_domain::WindowMaterial;
    use rune::{
        CloseResponse, Env, Key, KeyEvent, KeyPlatform, Mods, QuitReason, QuitResponse, Runtime,
        Shell as RuneShell,
    };

    use super::{CLOSE_TIMEOUT_TASK, Closing, FINAL_SAVE_TASK, QUIT_SAVE_TIMEOUT, Shell};
    use crate::background::Executor;
    use crate::background::manual::ManualExecutor;
    use crate::shell::{INITIAL_SIZE, SaveJob, app, app_with_executor};

    const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
    const JUST_BEFORE: Duration = Duration::from_millis(1);

    fn counted_save() -> (SaveJob, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        let calls = Arc::clone(&count);
        let job: SaveJob = Box::new(move || {
            calls.fetch_add(1, Ordering::SeqCst);
        });
        (job, count)
    }

    fn manual_runtime(
        material: WindowMaterial,
        save: Option<SaveJob>,
    ) -> (Runtime<Shell>, Arc<ManualExecutor>) {
        let executor = Arc::new(ManualExecutor::new());
        let shared: Arc<dyn Executor> = executor.clone();
        let mut runtime = app_with_executor(material, save, shared)
            .headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        (runtime, executor)
    }

    #[test]
    fn closing_with_nothing_to_save_closes_at_once() {
        let (mut runtime, _executor) = manual_runtime(WindowMaterial::Opaque, None);
        assert_eq!(runtime.request_close(), CloseResponse::Close);
        assert!(runtime.window_closed());
    }

    #[test]
    fn closing_during_a_slow_save_is_deferred_until_it_finishes() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(!runtime.window_closed());
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert!(!runtime.window_closed());
        assert_eq!(runtime.state.closing, Closing::Saving);
        assert_eq!(saves.load(Ordering::SeqCst), 0);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), None);
        assert_eq!(runtime.state.closing, Closing::Saving);

        executor.run_pending();
        assert_eq!(saves.load(Ordering::SeqCst), 1);
        assert_eq!(runtime.take_shell_request(), None);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
        assert_eq!(runtime.state.closing, Closing::Closed);
        executor.advance(QUIT_SAVE_TIMEOUT);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), None);
    }

    #[test]
    fn a_save_that_never_ends_quits_on_the_timeout() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        assert_eq!(runtime.state.closing, Closing::Saving);
        executor.hold(FINAL_SAVE_TASK);
        executor.advance(QUIT_SAVE_TIMEOUT.saturating_sub(JUST_BEFORE));
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), None);
        assert_eq!(runtime.state.closing, Closing::Saving);

        executor.advance(JUST_BEFORE);
        assert_eq!(runtime.take_shell_request(), None);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
        assert_eq!(runtime.state.closing, Closing::Closed);
        assert_eq!(saves.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn quit_request_goes_through_the_same_save_guard() {
        let (mut idle, _idle_executor) = manual_runtime(WindowMaterial::Opaque, None);
        assert_eq!(idle.request_quit(QuitReason::User), QuitResponse::Quit);
        assert!(idle.quitted());

        let (save, saves) = counted_save();
        let (mut saving, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(saving.request_quit(QuitReason::User), QuitResponse::Defer);
        assert!(!saving.quitted());
        assert_eq!(saving.state.closing, Closing::Saving);
        assert_eq!(saving.request_close(), CloseResponse::Defer);
        assert_eq!(saves.load(Ordering::SeqCst), 0);
        saving.frame(0.0);
        assert_eq!(saving.take_shell_request(), None);

        executor.run_pending();
        saving.frame(0.0);
        assert_eq!(saving.take_shell_request(), Some(RuneShell::Quit));
        assert_eq!(saving.state.closing, Closing::Closed);
    }

    #[test]
    fn a_save_finishing_after_the_timeout_does_not_finish_twice() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        executor.hold(FINAL_SAVE_TASK);
        executor.advance(QUIT_SAVE_TIMEOUT);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
        assert_eq!(runtime.state.closing, Closing::Closed);

        executor.release();
        assert_eq!(saves.load(Ordering::SeqCst), 1);
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), None);
        assert_eq!(runtime.state.closing, Closing::Closed);
    }

    #[test]
    fn a_save_still_waiting_outlives_the_shell() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        drop(runtime);
        executor.run_pending();
        assert_eq!(saves.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn the_quit_shortcut_goes_through_the_same_save_guard() {
        let quit = KeyEvent {
            key: Key::Command('q'),
            mods: Mods {
                cmd: true,
                ..Mods::default()
            },
        };
        let (mut idle, _idle_executor) = manual_runtime(WindowMaterial::Opaque, None);
        idle.set_key_platform(KeyPlatform::Mac);
        idle.key(quit.clone());
        idle.frame(0.0);
        assert_eq!(idle.take_shell_request(), Some(RuneShell::Quit));

        let (save, saves) = counted_save();
        let (mut saving, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        saving.set_key_platform(KeyPlatform::Mac);
        saving.key(quit);
        saving.frame(0.0);
        assert_eq!(saving.state.closing, Closing::Saving);
        assert_eq!(saving.take_shell_request(), None);

        executor.run_pending();
        saving.frame(0.0);
        assert_eq!(saves.load(Ordering::SeqCst), 1);
        assert_eq!(saving.take_shell_request(), Some(RuneShell::Quit));
    }

    #[test]
    fn a_save_ending_together_with_the_timeout_quits_once() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        executor.advance(QUIT_SAVE_TIMEOUT);
        runtime.frame(0.0);
        assert_eq!(saves.load(Ordering::SeqCst), 1);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
        runtime.frame(0.0);
        assert_eq!(runtime.take_shell_request(), None);
    }

    #[test]
    fn the_final_save_still_runs_when_its_timeout_cannot_start() {
        let (save, saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        executor.refuse(CLOSE_TIMEOUT_TASK);
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        executor.run_pending();
        runtime.frame(0.0);
        assert_eq!(saves.load(Ordering::SeqCst), 1);
        assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
    }

    #[test]
    fn the_window_closes_at_once_when_the_final_save_cannot_start() {
        let (save, _saves) = counted_save();
        let (mut runtime, executor) = manual_runtime(WindowMaterial::Opaque, Some(save));
        executor.refuse(FINAL_SAVE_TASK);
        assert_eq!(runtime.request_close(), CloseResponse::Close);
        assert!(runtime.window_closed());
    }

    #[test]
    fn the_final_save_runs_off_the_calling_thread() {
        let caller = std::thread::current().id();
        let (started_tx, started_rx) = mpsc::channel();
        let job: SaveJob = Box::new(move || {
            started_tx.send(std::thread::current().id()).unwrap_or(());
        });
        let mut runtime =
            app(WindowMaterial::Opaque, Some(job)).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(runtime.request_close(), CloseResponse::Defer);
        let worker = started_rx.recv_timeout(SIGNAL_DEADLINE).unwrap_or(caller);
        assert_ne!(worker, caller, "the save runs off the calling thread");
        assert_eq!(runtime.state.closing, Closing::Saving);
    }
}
