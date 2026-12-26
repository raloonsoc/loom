use std::time::Duration;

use rune::{CloseResponse, QuitResponse, Tx};

use super::Shell;
use crate::background::Change;

pub(super) const QUIT_SAVE_TIMEOUT: Duration = Duration::from_secs(2);
pub(super) const CLOSE_TIMEOUT_TASK: &str = "loom-close-timeout";

#[cfg(test)]
mod tests;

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
        self.flush_playback_volume();
        self.save_queue_before_close();
        let worker = self.saves.ensure_worker();
        if let Err(error) = &worker {
            tracing::warn!(%error, "could not start saving queued changes before closing");
        }
        if self.saves.is_idle() {
            self.mark_closed();
            return CloseResponse::Close;
        }
        self.closing = Closing::Saving;
        match self
            .background
            .after(CLOSE_TIMEOUT_TASK, QUIT_SAVE_TIMEOUT, |shell, tx| {
                shell.finish_closing(tx)
            }) {
            Ok(task) => self.close_timeout = Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not limit waiting for queued saves to finish");
                if worker.is_err() {
                    self.mark_closed();
                    return CloseResponse::Close;
                }
            }
        }
        CloseResponse::Defer
    }

    pub(super) fn on_saves_idle(&mut self, tx: &mut Tx) -> bool {
        if self.closing == Closing::Saving && self.saves.is_idle() {
            self.finish_closing(tx);
        }
        false
    }

    fn finish_closing(&mut self, tx: &mut Tx) -> Change {
        if self.closing == Closing::Closed {
            return Change::Silent;
        }
        tracing::info!("closing the window after the queued saves finish or their timeout");
        self.mark_closed();
        tx.quit();
        Change::Silent
    }

    fn mark_closed(&mut self) {
        self.close_timeout = None;
        self.closing = Closing::Closed;
        self.relaunch_into_update();
    }
}
