use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rune::AppHandle;

use super::Shell;
use crate::background::{Change, Executor, Job};

pub(super) const SAVE_WORKER_TASK: &str = "loom-saves";

#[cfg(test)]
mod tests;

struct SaveQueue {
    jobs: VecDeque<Job>,
    draining: bool,
}

type SharedQueue = (Mutex<SaveQueue>, Condvar);

#[derive(Clone)]
pub(super) struct Saves {
    shared: Arc<SharedQueue>,
    handle: AppHandle<Shell>,
    executor: Arc<dyn Executor>,
}

impl Saves {
    pub(super) fn new(handle: AppHandle<Shell>, executor: Arc<dyn Executor>) -> Self {
        Self {
            shared: Arc::new((
                Mutex::new(SaveQueue {
                    jobs: VecDeque::new(),
                    draining: false,
                }),
                Condvar::new(),
            )),
            handle,
            executor,
        }
    }

    pub(super) fn push(&self, job: impl FnOnce() + Send + 'static) {
        let mut queue = self.lock();
        queue.jobs.push_back(Box::new(job));
        if let Err(error) = self.start_locked(&mut queue) {
            tracing::warn!(%error, "could not start saving queued changes");
        }
    }

    pub(super) fn push_then(
        &self,
        job: impl FnOnce() + Send + 'static,
        done: impl FnOnce(&mut Shell) + Send + 'static,
    ) {
        self.push_with(job, move |shell, ()| {
            done(shell);
            Change::Silent
        });
    }

    pub(super) fn push_with<T: Send + 'static>(
        &self,
        job: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Shell, T) -> Change + Send + 'static,
    ) {
        let handle = self.handle.clone();
        self.push(move || {
            let mut finished = Some((done, job()));
            handle.update_if(move |shell, _| {
                finished
                    .take()
                    .is_some_and(|(done, value)| done(shell, value).redraws())
            });
        });
    }

    pub(super) fn ensure_worker(&self) -> io::Result<()> {
        let mut queue = self.lock();
        self.start_locked(&mut queue)
    }

    pub(super) fn is_idle(&self) -> bool {
        let queue = self.lock();
        queue.jobs.is_empty() && !queue.draining
    }

    pub(super) fn flush_blocking(&self, timeout: Duration) {
        let deadline = Instant::now() + timeout;
        let (lock, condvar) = &*self.shared;
        let mut queue = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(error) = self.start_locked(&mut queue) {
            tracing::warn!(%error, "could not start saving queued changes during quit");
            return;
        }
        while !queue.jobs.is_empty() || queue.draining {
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                tracing::warn!("timed out waiting for queued saves during quit");
                return;
            };
            let (guard, result) = condvar
                .wait_timeout(queue, remaining)
                .unwrap_or_else(PoisonError::into_inner);
            queue = guard;
            if result.timed_out() {
                tracing::warn!("timed out waiting for queued saves during quit");
                return;
            }
        }
    }

    fn start_locked(&self, queue: &mut SaveQueue) -> io::Result<()> {
        if queue.draining || queue.jobs.is_empty() {
            return Ok(());
        }
        let shared = Arc::clone(&self.shared);
        let handle = self.handle.clone();
        self.executor.run_after(
            SAVE_WORKER_TASK,
            Duration::ZERO,
            Box::new(move || drain(&shared, &handle)),
        )?;
        queue.draining = true;
        Ok(())
    }

    fn lock(&self) -> MutexGuard<'_, SaveQueue> {
        self.shared.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn drain(shared: &SharedQueue, handle: &AppHandle<Shell>) {
    loop {
        let Some(job) = next_job(shared) else {
            break;
        };
        job();
    }
    handle.update_if(Shell::on_saves_idle);
}

fn next_job(shared: &SharedQueue) -> Option<Job> {
    let mut queue = shared.0.lock().unwrap_or_else(PoisonError::into_inner);
    let job = queue.jobs.pop_front();
    if job.is_none() {
        queue.draining = false;
        shared.1.notify_all();
    }
    job
}
