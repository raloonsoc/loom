use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use rune::AppHandle;

use super::Shell;
use crate::background::{Executor, Job};

pub(super) const SAVE_WORKER_TASK: &str = "loom-saves";

#[cfg(test)]
mod tests;

struct SaveQueue {
    jobs: VecDeque<Job>,
    draining: bool,
    in_flight: usize,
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
                    in_flight: 0,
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
        let handle = self.handle.clone();
        self.push(move || {
            job();
            let mut done = Some(done);
            handle.update_if(move |shell, _| {
                if let Some(done) = done.take() {
                    done(shell);
                }
                false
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
        loop {
            let job = {
                let (lock, condvar) = &*self.shared;
                let mut queue = lock.lock().unwrap_or_else(PoisonError::into_inner);
                if let Some(job) = queue.jobs.pop_front() {
                    job
                } else if queue.in_flight > 0 {
                    let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                        tracing::warn!("timed out waiting for queued saves during quit");
                        return;
                    };
                    let (guard, result) = condvar
                        .wait_timeout(queue, remaining)
                        .unwrap_or_else(PoisonError::into_inner);
                    drop(guard);
                    if result.timed_out() {
                        tracing::warn!("timed out waiting for queued saves during quit");
                        return;
                    }
                    continue;
                } else {
                    queue.draining = false;
                    return;
                }
            };
            job();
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
        finish_job(shared);
    }
    handle.update_if(Shell::on_saves_idle);
}

fn next_job(shared: &SharedQueue) -> Option<Job> {
    let mut queue = shared.0.lock().unwrap_or_else(PoisonError::into_inner);
    let job = queue.jobs.pop_front();
    if job.is_some() {
        queue.in_flight += 1;
    } else {
        queue.draining = false;
        shared.1.notify_all();
    }
    job
}

fn finish_job(shared: &SharedQueue) {
    let mut queue = shared.0.lock().unwrap_or_else(PoisonError::into_inner);
    queue.in_flight = queue.in_flight.saturating_sub(1);
    if queue.jobs.is_empty() && queue.in_flight == 0 {
        queue.draining = false;
    }
    shared.1.notify_all();
}
