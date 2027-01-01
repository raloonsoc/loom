use std::collections::{HashMap, VecDeque};

use crate::{Change, Task};

use super::size::{CoverSize, SizedCover};
use super::source::Checked;
use super::{Cover, CoverCache, DOWNLOAD_TIMEOUT, Kept};

const CHECK_TASK: &str = "check kept cover";
const CHECK_TIMEOUT_TASK: &str = "expire kept cover check";

#[derive(Default)]
pub(super) struct Checks {
    waiting: VecDeque<SizedCover>,
    running: HashMap<SizedCover, Running>,
}

struct Running {
    _task: Task,
    _timeout: Option<Task>,
}

impl Checks {
    pub(super) fn running(&self) -> usize {
        self.running.len()
    }

    fn knows(&self, cover: &SizedCover) -> bool {
        self.running.contains_key(cover) || self.waiting.contains(cover)
    }
}

impl<S: 'static> CoverCache<S> {
    pub(super) fn ask_for_check(&mut self, cover: &SizedCover) {
        let due = matches!(
            self.covers.get(cover),
            Some(Cover::Ready(ready)) if ready.kept == Kept::Due
        );
        if due && !self.checks.knows(cover) {
            self.checks.waiting.push_back(cover.clone());
        }
    }

    pub(super) fn start_checks(&mut self) {
        while self.has_room() {
            let Some(cover) = self.checks.waiting.pop_front() else {
                return;
            };
            if self.is_shown(&cover) {
                self.start_check(&cover);
            }
        }
    }

    fn start_check(&mut self, cover: &SizedCover) {
        let source = self.source.clone();
        let checked = cover.clone();
        let finished = cover.clone();
        let select = self.select;
        let task = self.background.run(
            CHECK_TASK,
            move || source.check(&checked),
            move |state, result, _| {
                let Some(cache) = select(state) else {
                    return Change::Silent;
                };
                let change = cache.finish_check(&finished, result);
                cache.start_waiting();
                change
            },
        );
        match task {
            Ok(task) => {
                let running = Running {
                    _task: task,
                    _timeout: self.check_timeout(cover),
                };
                self.checks.running.insert(cover.clone(), running);
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the check of a cover");
                self.finish_check(cover, Checked::Failed);
            }
        }
    }

    fn check_timeout(&self, cover: &SizedCover) -> Option<Task> {
        let cover = cover.clone();
        let select = self.select;
        self.background
            .after(CHECK_TIMEOUT_TASK, DOWNLOAD_TIMEOUT, move |state, _| {
                if let Some(cache) = select(state) {
                    cache.finish_check(&cover, Checked::Failed);
                    cache.start_waiting();
                }
                Change::Silent
            })
            .inspect_err(|error| tracing::warn!(%error, "could not limit the check of a cover"))
            .ok()
    }

    fn finish_check(&mut self, cover: &SizedCover, result: Checked) -> Change {
        self.checks.running.remove(cover);
        let Some(Cover::Ready(ready)) = self.covers.get_mut(cover) else {
            return Change::Silent;
        };
        match result {
            Checked::Same => {
                ready.kept = Kept::Checked;
                Change::Silent
            }
            Checked::Failed => {
                ready.kept = Kept::NotAnswered;
                Change::Silent
            }
            Checked::Changed(image) => {
                ready.kept = Kept::Checked;
                ready.image = image;
                ready.extracting = None;
                if cover.size == CoverSize::Standard && self.colors.remove(&cover.id).is_some() {
                    self.colors(&cover.id);
                }
                Change::Visible
            }
        }
    }
}
