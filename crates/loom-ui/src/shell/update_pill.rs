use std::sync::Arc;
use std::time::Duration;

use loom_domain::UpdateChannel;
use loom_update::{AppVersion, AvailableUpdate, PreparedUpdate, UpdateError};
use rune::{CloseResponse, Tx};

use super::Shell;
use super::window_close::Closing;
use crate::Updater;
use crate::background::{Change, Task};

pub(super) const INSTALLED_VERSION: &str = concat!("v", env!("CARGO_PKG_VERSION"));

mod view;

#[cfg(test)]
mod tests;

const NIGHTLY_SHORT_VERSION: &str = "nightly";
const UPDATE_CHECK_INTERVAL: Duration = Duration::from_mins(15);
const UPDATE_CHECK_TASK: &str = "loom-update-check";
const UPDATE_TIMER_TASK: &str = "loom-update-timer";
const PREPARE_UPDATE_TASK: &str = "loom-update-prepare";

pub(super) struct SelfUpdates {
    updater: Arc<dyn Updater>,
    pub(super) stage: UpdateStage,
    pub(super) schedule: CheckSchedule,
    pub(super) last_check: LastCheck,
    prepared: Option<PreparedUpdate>,
    prepare: Option<Task>,
}

pub(super) enum CheckSchedule {
    Idle,
    Waiting { _timer: Task },
    Running { _check: Task },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LastCheck {
    Never,
    Succeeded,
    Failed,
}

pub(super) enum UpdateStage {
    Hidden,
    Available(AvailableUpdate, String),
    Preparing(AvailableUpdate),
    Failed(AvailableUpdate, String),
}

impl SelfUpdates {
    pub(super) fn new(updater: Arc<dyn Updater>) -> Self {
        Self {
            updater,
            stage: UpdateStage::Hidden,
            schedule: CheckSchedule::Idle,
            last_check: LastCheck::Never,
            prepared: None,
            prepare: None,
        }
    }

    fn forget_check(&mut self) {
        self.schedule = CheckSchedule::Idle;
        self.stage = UpdateStage::Hidden;
        self.last_check = LastCheck::Never;
    }

    fn fail_preparing(&mut self, update: AvailableUpdate) {
        let message = format!("Update to {} failed · Retry", update.version);
        self.stage = UpdateStage::Failed(update, message);
    }
}

pub(super) fn short_version(installed: &str) -> String {
    match installed.parse::<AppVersion>() {
        Ok(version) if version.is_nightly() => NIGHTLY_SHORT_VERSION.to_owned(),
        Ok(_) | Err(_) => format!("v{installed}"),
    }
}

impl Shell {
    pub(super) fn switch_update_channel(&mut self, channel: UpdateChannel) {
        let Some(updates) = self.self_updates.as_mut() else {
            return;
        };
        if channel == self.settings.update_channel
            || matches!(updates.stage, UpdateStage::Preparing(_))
        {
            return;
        }
        updates.forget_check();
        self.change_settings(|settings| settings.update_channel = channel);
        self.check_for_updates();
    }

    pub(super) fn check_for_updates(&mut self) {
        if self.closing == Closing::Closed {
            return;
        }
        let Some(updates) = self.self_updates.as_mut() else {
            return;
        };
        if matches!(updates.schedule, CheckSchedule::Running { .. }) {
            return;
        }
        let checker = Arc::clone(&updates.updater);
        let channel = self.settings.update_channel;
        match self.background.run(
            UPDATE_CHECK_TASK,
            move || checker.check(channel),
            |shell, found, _| shell.finish_update_check(found),
        ) {
            Ok(task) => updates.schedule = CheckSchedule::Running { _check: task },
            Err(error) => {
                tracing::warn!(%error, "could not schedule a Loom update check");
                updates.last_check = LastCheck::Failed;
                self.schedule_update_check();
            }
        }
    }

    fn schedule_update_check(&mut self) {
        let Some(updates) = self.self_updates.as_mut() else {
            return;
        };
        match self
            .background
            .after(UPDATE_TIMER_TASK, UPDATE_CHECK_INTERVAL, |shell, _| {
                shell.check_for_updates();
                Change::Visible
            }) {
            Ok(task) => updates.schedule = CheckSchedule::Waiting { _timer: task },
            Err(error) => {
                tracing::warn!(%error, "could not schedule the next Loom update check");
                updates.schedule = CheckSchedule::Idle;
            }
        }
    }

    fn finish_update_check(
        &mut self,
        found: Result<Option<AvailableUpdate>, UpdateError>,
    ) -> Change {
        if self.closing == Closing::Closed {
            return Change::Silent;
        }
        self.schedule_update_check();
        let Some(updates) = self.self_updates.as_mut() else {
            return Change::Silent;
        };
        updates.last_check = if found.is_ok() {
            LastCheck::Succeeded
        } else {
            LastCheck::Failed
        };
        let update = match found {
            Ok(Some(update)) => update,
            Ok(None) => return Change::Visible,
            Err(error) => {
                tracing::warn!(%error, "could not check for a Loom update");
                return Change::Visible;
            }
        };
        if !matches!(
            updates.stage,
            UpdateStage::Hidden | UpdateStage::Available(..)
        ) {
            return Change::Visible;
        }
        tracing::info!(version = %update.version, "a Loom update is available");
        let message = format!("Update to {}", update.version);
        updates.stage = UpdateStage::Available(update, message);
        Change::Visible
    }

    pub(super) fn restart_to_update(&mut self, _: &mut Tx) {
        if self.closing == Closing::Closed {
            return;
        }
        let Some(updates) = self.self_updates.as_mut() else {
            return;
        };
        let (UpdateStage::Available(update, _) | UpdateStage::Failed(update, _)) = &updates.stage
        else {
            return;
        };
        let update = update.clone();
        let pending = update.clone();
        let preparer = Arc::clone(&updates.updater);
        match self.background.run(
            PREPARE_UPDATE_TASK,
            move || preparer.prepare(&pending),
            Self::finish_preparing_update,
        ) {
            Ok(task) => {
                updates.prepare = Some(task);
                updates.stage = UpdateStage::Preparing(update);
            }
            Err(error) => {
                tracing::error!(%error, "could not schedule preparing the Loom update");
                updates.fail_preparing(update);
            }
        }
    }

    fn finish_preparing_update(
        &mut self,
        prepared: Result<PreparedUpdate, UpdateError>,
        tx: &mut Tx,
    ) -> Change {
        if self.closing == Closing::Closed {
            return Change::Silent;
        }
        let Some(updates) = self.self_updates.as_mut() else {
            return Change::Silent;
        };
        updates.prepare = None;
        match prepared {
            Ok(prepared) => updates.prepared = Some(prepared),
            Err(error) => {
                tracing::error!(%error, "could not prepare the Loom update");
                if let UpdateStage::Preparing(update) = &updates.stage {
                    updates.fail_preparing(update.clone());
                }
                return Change::Visible;
            }
        }
        if self.close_requested() == CloseResponse::Close {
            tx.quit();
        }
        Change::Silent
    }

    pub(super) fn relaunch_into_update(&mut self) {
        let Some(updates) = self.self_updates.as_mut() else {
            return;
        };
        updates.schedule = CheckSchedule::Idle;
        updates.prepare = None;
        let Some(prepared) = updates.prepared.take() else {
            return;
        };
        if let Err(error) = updates.updater.apply(&prepared) {
            tracing::error!(%error, "could not start the updated Loom");
        }
    }
}
