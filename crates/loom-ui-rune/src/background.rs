use std::io;
use std::marker::PhantomData;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use rune::{AppHandle, Tx};

pub type Job = Box<dyn FnOnce() + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Visible,
    Silent,
}

impl Change {
    fn redraws(self) -> bool {
        self == Self::Visible
    }
}

pub type Tick = ControlFlow<Change, Change>;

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
    #[must_use]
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
    pub fn spawn(
        &self,
        name: &'static str,
        work: impl FnOnce() + Send + 'static,
    ) -> io::Result<()> {
        self.executor
            .run_after(name, Duration::ZERO, Box::new(work))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the work.
    pub fn run<T: Send + 'static>(
        &self,
        name: &'static str,
        work: impl FnOnce() -> T + Send + 'static,
        apply: impl FnOnce(&mut S, T, &mut Tx) -> Change + Send + 'static,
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
        apply: impl FnOnce(&mut S, T, &mut Tx) -> Change + Send + 'static,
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
                if seen.load(Ordering::Acquire) {
                    return;
                }
                handle.update_if(move |state, tx| {
                    if seen.load(Ordering::Acquire) {
                        return false;
                    }
                    apply(state, value, tx).redraws()
                });
            }),
        )?;
        Ok(Task::new(cancelled))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the timer.
    pub fn run_after_when<T: Send + 'static>(
        &self,
        name: &'static str,
        delay: Duration,
        work: impl FnMut() -> Option<T> + Send + 'static,
        apply: impl FnOnce(&mut S, T, &mut Tx) -> Change + Send + 'static,
    ) -> io::Result<Task> {
        let cancelled = Arc::new(AtomicBool::new(false));
        schedule_when(
            name,
            delay,
            Arc::clone(&cancelled),
            self.handle.clone(),
            &self.executor,
            Arc::new(Mutex::new(work)),
            Arc::new(Mutex::new(Some(apply))),
        )?;
        Ok(Task::new(cancelled))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the listener.
    pub fn listen<T: Send + 'static>(
        &self,
        name: &'static str,
        interval: Duration,
        receiver: Receiver<T>,
        apply: impl FnMut(&mut S, Vec<T>, &mut Tx) -> Change + Send + 'static,
    ) -> io::Result<Task> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let listener = Arc::new(Listener {
            handle: self.handle.clone(),
            executor: Arc::clone(&self.executor),
            name,
            interval,
            cancelled: Arc::clone(&cancelled),
            receiver: Mutex::new(receiver),
            apply: Mutex::new(apply),
        });
        schedule_listener(&listener)?;
        Ok(Task::new(cancelled))
    }

    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the timer.
    pub fn after(
        &self,
        name: &'static str,
        delay: Duration,
        apply: impl FnOnce(&mut S, &mut Tx) -> Change + Send + 'static,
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
        tick: impl FnMut(&mut S, &mut Tx) -> Tick + Send + 'static,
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

struct Listener<S: 'static, T: Send + 'static, F> {
    handle: AppHandle<S>,
    executor: Arc<dyn Executor>,
    name: &'static str,
    interval: Duration,
    cancelled: Arc<AtomicBool>,
    receiver: Mutex<Receiver<T>>,
    apply: Mutex<F>,
}

fn schedule_listener<S, T, F>(listener: &Arc<Listener<S, T, F>>) -> io::Result<()>
where
    S: 'static,
    T: Send + 'static,
    F: FnMut(&mut S, Vec<T>, &mut Tx) -> Change + Send + 'static,
{
    let executor = Arc::clone(&listener.executor);
    let handle = listener.handle.clone();
    let name = listener.name;
    let interval = listener.interval;
    let listener = Arc::clone(listener);
    executor.run_after(
        name,
        interval,
        Box::new(move || {
            if listener.cancelled.load(Ordering::Acquire) {
                return;
            }
            let (received, open) = {
                let receiver = listener
                    .receiver
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                drain_channel(&receiver)
            };
            if open && let Err(error) = schedule_listener(&listener) {
                tracing::error!(%error, task = name, "could not reschedule a channel listener");
            }
            if received.is_empty() && open {
                return;
            }
            let listener_for_update = Arc::clone(&listener);
            handle.update_if(move |state, tx| {
                if listener_for_update.cancelled.load(Ordering::Acquire) {
                    return false;
                }
                let mut apply = listener_for_update
                    .apply
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                apply(state, received, tx).redraws()
            });
        }),
    )
}

fn drain_channel<T>(receiver: &Receiver<T>) -> (Vec<T>, bool) {
    let mut messages = Vec::new();
    loop {
        match receiver.try_recv() {
            Ok(value) => messages.push(value),
            Err(TryRecvError::Empty) => return (messages, true),
            Err(TryRecvError::Disconnected) => return (messages, false),
        }
    }
}

fn schedule_when<S: 'static, T: Send + 'static, W, A>(
    name: &'static str,
    delay: Duration,
    cancelled: Arc<AtomicBool>,
    handle: AppHandle<S>,
    executor: &Arc<dyn Executor>,
    work: Arc<Mutex<W>>,
    apply: Arc<Mutex<Option<A>>>,
) -> io::Result<()>
where
    W: FnMut() -> Option<T> + Send + 'static,
    A: FnOnce(&mut S, T, &mut Tx) -> Change + Send + 'static,
{
    let job_executor = Arc::clone(executor);
    let job_handle = handle.clone();
    executor.run_after(
        name,
        delay,
        Box::new(move || {
            if cancelled.load(Ordering::Acquire) {
                return;
            }
            let value = {
                let mut work = work.lock().unwrap_or_else(PoisonError::into_inner);
                work()
            };
            let Some(value) = value else {
                if cancelled.load(Ordering::Acquire) {
                    return;
                }
                if let Err(error) = schedule_when(
                    name,
                    delay,
                    Arc::clone(&cancelled),
                    job_handle,
                    &job_executor,
                    work,
                    apply,
                ) {
                    tracing::error!(%error, task = name, "could not reschedule waiting task");
                }
                return;
            };
            let apply = Arc::clone(&apply);
            handle.update_if(move |state, tx| {
                if cancelled.load(Ordering::Acquire) {
                    return false;
                }
                let Some(apply) = apply.lock().unwrap_or_else(PoisonError::into_inner).take()
                else {
                    return false;
                };
                apply(state, value, tx).redraws()
            });
        }),
    )
}

fn schedule_tick<S: 'static, T: FnMut(&mut S, &mut Tx) -> Tick + Send + 'static>(
    name: &'static str,
    interval: Duration,
    cancelled: Arc<AtomicBool>,
    handle: AppHandle<S>,
    executor: &Arc<dyn Executor>,
    mut tick: T,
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
            handle.update_if(move |state, tx| {
                if next_cancelled.load(Ordering::Acquire) {
                    return false;
                }
                let change = match tick(state, tx) {
                    ControlFlow::Continue(change) => change,
                    ControlFlow::Break(change) => return change.redraws(),
                };
                if next_cancelled.load(Ordering::Acquire) {
                    return change.redraws();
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
                change.redraws()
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
