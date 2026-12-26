use std::io;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::{Executor, Job};

const REFUSED: &str = "the executor refuses this job";

pub(crate) struct ManualExecutor {
    state: Mutex<Schedule>,
}

impl ManualExecutor {
    pub(crate) fn new() -> Self {
        Self {
            state: Mutex::new(Schedule::default()),
        }
    }

    pub(crate) fn advance(&self, delta: Duration) {
        let target = self.lock().now + delta;
        while let Some(job) = self.take_due(target) {
            job();
        }
        self.lock().now = target;
    }

    pub(crate) fn run_pending(&self) {
        self.advance(Duration::ZERO);
    }

    pub(crate) fn hold(&self, name: &'static str) {
        self.lock().held = Some(name);
    }

    pub(crate) fn refuse(&self, name: &'static str) {
        self.lock().refused.push(name);
    }

    pub(crate) fn release(&self) {
        self.lock().held = None;
        self.run_pending();
    }

    pub(crate) fn pending(&self) -> usize {
        self.lock().queue.len()
    }

    pub(crate) fn pending_named(&self, name: &'static str) -> bool {
        self.lock()
            .queue
            .iter()
            .any(|scheduled| scheduled.name == name)
    }

    fn lock(&self) -> MutexGuard<'_, Schedule> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn take_due(&self, target: Duration) -> Option<Job> {
        let mut state = self.lock();
        let index = state
            .queue
            .iter()
            .enumerate()
            .filter(|(_, scheduled)| scheduled.due <= target && state.held != Some(scheduled.name))
            .min_by_key(|(_, scheduled)| (scheduled.due, scheduled.sequence))
            .map(|(index, _)| index)?;
        let scheduled = state.queue.remove(index);
        if scheduled.due > state.now {
            state.now = scheduled.due;
        }
        Some(scheduled.job)
    }
}

impl Executor for ManualExecutor {
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()> {
        let mut state = self.lock();
        if state.refused.contains(&name) {
            return Err(io::Error::other(REFUSED));
        }
        let due = state.now + delay;
        let sequence = state.next_sequence;
        state.next_sequence += 1;
        state.queue.push(Scheduled {
            name,
            due,
            sequence,
            job,
        });
        Ok(())
    }
}

#[derive(Default)]
struct Schedule {
    now: Duration,
    next_sequence: u64,
    held: Option<&'static str>,
    refused: Vec<&'static str>,
    queue: Vec<Scheduled>,
}

struct Scheduled {
    name: &'static str,
    due: Duration,
    sequence: u64,
    job: Job,
}
