use std::io;
use std::marker::PhantomData;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rune::{AppHandle, Tx};

pub type Job = Box<dyn FnOnce() + Send>;

pub trait Executor: Send + Sync {
    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the job.
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()>;
}

#[derive(Debug, Clone, Copy, Default)]
pub struct ThreadExecutor;

impl Executor for ThreadExecutor {
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()> {
        if delay.is_zero() {
            rune::task::spawn(name, job)
        } else {
            rune::task::spawn_after(name, delay, job)
        }
    }
}

pub struct Background<S: 'static> {
    handle: AppHandle<S>,
    executor: Arc<dyn Executor>,
    not_send: PhantomData<Rc<()>>,
}

impl<S: 'static> Clone for Background<S> {
    fn clone(&self) -> Self {
        Self {
            handle: self.handle.clone(),
            executor: Arc::clone(&self.executor),
            not_send: PhantomData,
        }
    }
}

impl<S: 'static> Background<S> {
    pub fn new(handle: AppHandle<S>, executor: Arc<dyn Executor>) -> Self {
        Self {
            handle,
            executor,
            not_send: PhantomData,
        }
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the work.
    pub fn run<T: Send + 'static>(
        &self,
        name: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
        apply: impl FnOnce(&mut S, T, &mut Tx) + Send + 'static,
    ) -> io::Result<Task> {
        self.run_after(name, Duration::ZERO, work, apply)
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the work.
    pub fn run_after<T: Send + 'static>(
        &self,
        name: &'static str,
        delay: Duration,
        work: impl FnOnce() -> T + Send + 'static,
        apply: impl FnOnce(&mut S, T, &mut Tx) + Send + 'static,
    ) -> io::Result<Task> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&cancelled);
        let handle = self.handle.clone();
        self.executor.run_after(
            name,
            delay,
            Box::new(move || {
                if seen.load(Ordering::Acquire) {
                    return;
                }
                let value = work();
                handle.update_if(move |state, tx| {
                    if seen.load(Ordering::Acquire) {
                        return false;
                    }
                    apply(state, value, tx);
                    true
                });
            }),
        )?;
        Ok(Task::new(cancelled))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the timer.
    pub fn after(
        &self,
        name: &'static str,
        delay: Duration,
        apply: impl FnOnce(&mut S, &mut Tx) + Send + 'static,
    ) -> io::Result<Task> {
        self.run_after(name, delay, || (), move |state, (), tx| apply(state, tx))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the timer.
    pub fn every(
        &self,
        name: &'static str,
        interval: Duration,
        tick: impl FnMut(&mut S, &mut Tx) + Send + 'static,
    ) -> io::Result<Task> {
        let cancelled = Arc::new(AtomicBool::new(false));
        schedule_tick(
            name,
            interval,
            Arc::clone(&cancelled),
            self.handle.clone(),
            &self.executor,
            tick,
        )?;
        Ok(Task::new(cancelled))
    }
}

fn schedule_tick<S: 'static, T: FnMut(&mut S, &mut Tx) + Send + 'static>(
    name: &'static str,
    interval: Duration,
    cancelled: Arc<AtomicBool>,
    handle: AppHandle<S>,
    executor: &Arc<dyn Executor>,
    tick: T,
) -> io::Result<()> {
    let job_executor = Arc::clone(executor);
    executor.run_after(
        name,
        interval,
        Box::new(move || {
            if cancelled.load(Ordering::Acquire) {
                return;
            }
            let next_cancelled = Arc::clone(&cancelled);
            let next_handle = handle.clone();
            let next_executor = Arc::clone(&job_executor);
            let mut tick = Some(tick);
            handle.update_if(move |state, tx| {
                if next_cancelled.load(Ordering::Acquire) {
                    return false;
                }
                let Some(mut tick) = tick.take() else {
                    return false;
                };
                tick(state, tx);
                if next_cancelled.load(Ordering::Acquire) {
                    return true;
                }
                if let Err(error) = schedule_tick(
                    name,
                    interval,
                    Arc::clone(&next_cancelled),
                    next_handle,
                    &next_executor,
                    tick,
                ) {
                    tracing::error!(%error, task = name, "could not reschedule periodic task");
                }
                true
            });
        }),
    )
}

#[must_use]
pub struct Task {
    cancelled: Option<Arc<AtomicBool>>,
    not_send: PhantomData<Rc<()>>,
}

impl Task {
    fn new(cancelled: Arc<AtomicBool>) -> Self {
        Self {
            cancelled: Some(cancelled),
            not_send: PhantomData,
        }
    }

    pub fn detach(mut self) {
        self.cancelled = None;
    }
}

impl Drop for Task {
    fn drop(&mut self) {
        if let Some(cancelled) = &self.cancelled {
            cancelled.store(true, Ordering::Release);
        }
    }
}

#[cfg(test)]
pub(crate) mod manual;

#[cfg(test)]
mod tests;
