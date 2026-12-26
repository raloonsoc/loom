use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use super::{Executor, Job};

pub(crate) struct ManualExecutor {
    state: Arc<Mutex<Schedule>>,
}

impl ManualExecutor {
    pub(crate) fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(Schedule::default())),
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

    pub(crate) fn run_named(&self, name: &str) {
        while let Some(job) = self.take_named(name) {
            job();
        }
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
            .filter(|(_, scheduled)| scheduled.due <= target)
            .min_by_key(|(_, scheduled)| (scheduled.due, scheduled.sequence))
            .map(|(index, _)| index)?;
        let scheduled = state.queue.remove(index);
        if scheduled.due > state.now {
            state.now = scheduled.due;
        }
        Some(scheduled.job)
    }

    fn take_named(&self, name: &str) -> Option<Job> {
        let mut state = self.lock();
        let index = state
            .queue
            .iter()
            .enumerate()
            .filter(|(_, scheduled)| scheduled.name == name)
            .min_by_key(|(_, scheduled)| (scheduled.due, scheduled.sequence))
            .map(|(index, _)| index)?;
        let scheduled = state.queue.remove(index);
        if scheduled.due > state.now {
            state.now = scheduled.due;
        }
        Some(scheduled.job)
    }
}

impl Clone for ManualExecutor {
    fn clone(&self) -> Self {
        Self {
            state: Arc::clone(&self.state),
        }
    }
}

impl Executor for ManualExecutor {
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()> {
        let mut state = self.lock();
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
    queue: Vec<Scheduled>,
}

struct Scheduled {
    name: &'static str,
    due: Duration,
    sequence: u64,
    job: Job,
}
