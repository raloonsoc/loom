use std::collections::VecDeque;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use rune::AppHandle;

use super::Shell;
use crate::background::{Executor, Job};

pub(super) const SAVE_WORKER_TASK: &str = "loom-saves";

#[cfg(test)]
mod tests;

struct SaveQueue {
    jobs: VecDeque<Job>,
    draining: bool,
}

#[derive(Clone)]
pub(super) struct Saves {
    shared: Arc<Mutex<SaveQueue>>,
    handle: AppHandle<Shell>,
    executor: Arc<dyn Executor>,
}

impl Saves {
    pub(super) fn new(handle: AppHandle<Shell>, executor: Arc<dyn Executor>) -> Self {
        Self {
            shared: Arc::new(Mutex::new(SaveQueue {
                jobs: VecDeque::new(),
                draining: false,
            })),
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
        self.shared.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn drain(shared: &Mutex<SaveQueue>, handle: &AppHandle<Shell>) {
    loop {
        let Some(job) = next_job(shared) else {
            break;
        };
        job();
    }
    handle.update_if(Shell::on_saves_idle);
}

fn next_job(shared: &Mutex<SaveQueue>) -> Option<Job> {
    let mut queue = shared.lock().unwrap_or_else(PoisonError::into_inner);
    let job = queue.jobs.pop_front();
    if job.is_none() {
        queue.draining = false;
    }
    job
}
