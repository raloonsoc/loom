use std::io;
use std::marker::PhantomData;
use std::ops::ControlFlow;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvError, TryRecvError};
use std::thread;
use std::time::Duration;

use rune::{AppHandle, Tx};

pub type Job = Box<dyn FnOnce() + Send>;
pub type Listener = Box<dyn FnMut(Wait) -> ControlFlow<()> + Send>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    UntilSomethingArrives,
    Never,
}

impl Wait {
    fn receive<T>(self, receiver: &Receiver<T>) -> Result<Vec<T>, RecvError> {
        let mut arrived = match self {
            Self::UntilSomethingArrives => vec![receiver.recv()?],
            Self::Never => Vec::new(),
        };
        loop {
            match receiver.try_recv() {
                Ok(value) => arrived.push(value),
                Err(TryRecvError::Disconnected) if arrived.is_empty() => return Err(RecvError),
                Err(TryRecvError::Empty | TryRecvError::Disconnected) => return Ok(arrived),
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Visible,
    Silent,
}

impl Change {
    pub(crate) fn of(changes: &[Self]) -> Self {
        if changes.contains(&Self::Visible) {
            Self::Visible
        } else {
            Self::Silent
        }
    }

    pub(crate) fn redraws(self) -> bool {
        self == Self::Visible
    }
}

pub type Tick = ControlFlow<Change, Change>;

pub trait Executor: Send + Sync {
    /// # Errors
    ///
    /// Returns an error when the executor cannot schedule the job.
    fn run_after(&self, name: &'static str, delay: Duration, job: Job) -> io::Result<()>;

    /// # Errors
    ///
    /// Returns an error when the executor cannot start listening.
    fn listen(&self, name: &'static str, listener: Listener) -> io::Result<()>;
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

    fn listen(&self, name: &'static str, mut listener: Listener) -> io::Result<()> {
        thread::Builder::new()
            .name(name.to_owned())
            .spawn(move || while listener(Wait::UntilSomethingArrives).is_continue() {})
            .map(drop)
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
    /// Returns an error when the executor cannot start listening.
    pub fn listen<T: Send + 'static>(
        &self,
        name: &'static str,
        receiver: Receiver<T>,
        apply: impl Fn(&mut S, Vec<T>, &mut Tx) -> Change + Send + Sync + 'static,
    ) -> io::Result<Task> {
        let cancelled = Arc::new(AtomicBool::new(false));
        let seen = Arc::clone(&cancelled);
        let handle = self.handle.clone();
        let apply = Arc::new(apply);
        self.executor.listen(
            name,
            Box::new(move |wait| {
                if seen.load(Ordering::Acquire) {
                    return ControlFlow::Break(());
                }
                let Ok(arrived) = wait.receive(&receiver) else {
                    return ControlFlow::Break(());
                };
                if arrived.is_empty() {
                    return ControlFlow::Continue(());
                }
                let seen = Arc::clone(&seen);
                let apply = Arc::clone(&apply);
                handle.update_if(move |state, tx| {
                    if seen.load(Ordering::Acquire) {
                        return false;
                    }
                    apply(state, arrived, tx).redraws()
                });
                ControlFlow::Continue(())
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
