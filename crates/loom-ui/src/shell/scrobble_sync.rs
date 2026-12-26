use std::ops::ControlFlow;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_domain::{Submission, TrackId};
use loom_subsonic::SubsonicError;

use super::Shell;
use super::library::PageId;
use crate::background::{Background, Change, Task};
use crate::{MusicLibrary, ScrobbleBacklog};

pub(in crate::shell) const SCROBBLE_RETRY_INTERVAL: Duration = Duration::from_secs(60);
const SCROBBLE_RETRY_TASK: &str = "loom-scrobble-retry";
const SCROBBLE_KEEP_TASK: &str = "loom-scrobble-keep";
const SCROBBLE_FLUSH_TASK: &str = "loom-scrobble-flush";
const SCROBBLE_NOW_PLAYING_TASK: &str = "loom-scrobble-now-playing";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Flush {
    Idle,
    Running,
    RunningWithMore,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Delivery {
    Confirmed,
    Rejected,
    Unreachable,
}

pub(in crate::shell) struct ScrobbleSync {
    library: Arc<dyn MusicLibrary>,
    backlog: Arc<dyn ScrobbleBacklog>,
    flush: Flush,
    owner: PageId,
    background: Background<Shell>,
    _retry: Option<Task>,
}

impl ScrobbleSync {
    pub(in crate::shell) fn new(
        library: Arc<dyn MusicLibrary>,
        backlog: Arc<dyn ScrobbleBacklog>,
        owner: PageId,
        background: Background<Shell>,
    ) -> Self {
        let retry = background.every(
            SCROBBLE_RETRY_TASK,
            SCROBBLE_RETRY_INTERVAL,
            move |shell: &mut Shell, _| {
                if let Some(sync) = shell
                    .browser_owned_mut(owner)
                    .map(|browser| &mut browser.scrobbles)
                {
                    sync.flush();
                }
                ControlFlow::Continue(Change::Silent)
            },
        );
        let retry = match retry {
            Ok(task) => Some(task),
            Err(error) => {
                tracing::warn!(%error, "could not schedule the scrobble retry");
                None
            }
        };
        let mut sync = Self {
            library,
            backlog,
            flush: Flush::Idle,
            owner,
            background,
            _retry: retry,
        };
        sync.flush();
        sync
    }

    pub(in crate::shell) fn report(&self, track: TrackId, submission: Submission) {
        match submission {
            Submission::NowPlaying => self.announce(track),
            Submission::Played { started_at } => self.keep_play(track, started_at),
        }
    }

    fn announce(&self, track: TrackId) {
        let library = Arc::clone(&self.library);
        if let Err(error) = self.background.spawn(SCROBBLE_NOW_PLAYING_TASK, move || {
            if let Err(error) = library.scrobble(&track, &Submission::NowPlaying) {
                tracing::warn!(%error, %track, "the server did not show the track as now playing");
            }
        }) {
            tracing::warn!(%error, "could not schedule the now playing report");
        }
    }

    fn keep_play(&self, track: TrackId, started_at: SystemTime) {
        let library = Arc::clone(&self.library);
        let backlog = Arc::clone(&self.backlog);
        let submission = Submission::Played { started_at };
        let owner = self.owner;
        let scheduled = self.background.run(
            SCROBBLE_KEEP_TASK,
            move || {
                let kept = backlog.keep(&track, started_at);
                if let Err(error) = &kept {
                    tracing::warn!(%error, "could not keep the play for retrying");
                    if let Err(error) = library.scrobble(&track, &submission) {
                        tracing::warn!(%error, %track, "the server did not record the play");
                    }
                }
                kept.is_ok()
            },
            move |shell, kept, _| {
                if kept
                    && let Some(sync) = shell
                        .browser_owned_mut(owner)
                        .map(|browser| &mut browser.scrobbles)
                {
                    sync.flush();
                }
                Change::Silent
            },
        );
        match scheduled {
            Ok(task) => task.detach(),
            Err(error) => tracing::warn!(%error, "could not schedule keeping the play"),
        }
    }

    fn flush(&mut self) {
        if self.flush != Flush::Idle {
            self.flush = Flush::RunningWithMore;
            return;
        }
        self.flush = Flush::Running;
        let library = Arc::clone(&self.library);
        let backlog = Arc::clone(&self.backlog);
        let owner = self.owner;
        let scheduled = self.background.run(
            SCROBBLE_FLUSH_TASK,
            move || send_pending(library.as_ref(), backlog.as_ref()),
            move |shell, (), _| {
                let Some(sync) = shell
                    .browser_owned_mut(owner)
                    .map(|browser| &mut browser.scrobbles)
                else {
                    return Change::Silent;
                };
                let more = sync.flush == Flush::RunningWithMore;
                sync.flush = Flush::Idle;
                if more {
                    sync.flush();
                }
                Change::Silent
            },
        );
        match scheduled {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(%error, "could not send the waiting plays");
                self.flush = Flush::Idle;
            }
        }
    }
}

fn send_pending(library: &dyn MusicLibrary, backlog: &dyn ScrobbleBacklog) {
    let pending = match backlog.pending() {
        Ok(pending) => pending,
        Err(error) => {
            tracing::warn!(%error, "could not read the plays waiting to be sent");
            return;
        }
    };
    for play in pending {
        let submission = Submission::Played {
            started_at: play.started_at,
        };
        match deliver(library.scrobble(&play.track, &submission)) {
            Delivery::Unreachable => return,
            Delivery::Rejected => {
                tracing::warn!(track = %play.track, "the server refused a play, dropping it");
            }
            Delivery::Confirmed => {}
        }
        if let Err(error) = backlog.remove(play.id) {
            tracing::warn!(%error, "could not forget a play the server answered");
            return;
        }
    }
}

fn deliver(result: Result<(), SubsonicError>) -> Delivery {
    match result {
        Ok(()) => Delivery::Confirmed,
        Err(SubsonicError::Server { .. }) => Delivery::Rejected,
        Err(error) => {
            tracing::debug!(%error, "the server is unreachable, keeping plays for later");
            Delivery::Unreachable
        }
    }
}

#[cfg(test)]
mod tests;
