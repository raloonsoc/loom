use std::io;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

use rune::{App, AppSpec, Cx, El, Env, Runtime, Tx, col};

use super::manual::ManualExecutor;
use super::{Background, Change, Executor, Job, Listener, Task, ThreadExecutor, Tick};

const SIZE: (f32, f32) = (10.0, 10.0);
const DELAY: Duration = Duration::from_millis(100);
const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
const HALF_DELAY: Duration = Duration::from_millis(50);

struct TestState {
    background: Background<TestState>,
    value: u32,
    ticks: u32,
    task: Option<Task>,
    applied: Vec<u32>,
    renders: AtomicUsize,
}

fn view(state: &TestState, _cx: &mut Cx<TestState>) -> El {
    state.renders.fetch_add(1, Ordering::SeqCst);
    col()
}

fn runtime_with(executor: Arc<dyn Executor>) -> Runtime<TestState> {
    let app = App::new(AppSpec::without_init("test", SIZE, view));
    let handle = app.handle();
    let mut runtime = app
        .init(move || TestState {
            background: Background::new(handle, executor),
            value: 0,
            ticks: 0,
            task: None,
            applied: Vec::new(),
            renders: AtomicUsize::new(0),
        })
        .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    runtime
}

fn manual_runtime() -> (Runtime<TestState>, Arc<ManualExecutor>) {
    let executor = Arc::new(ManualExecutor::new());
    let shared: Arc<dyn Executor> = executor.clone();
    (runtime_with(shared), executor)
}

fn store_values(state: &mut TestState, values: Vec<u32>, _: &mut Tx) -> Change {
    state.applied.extend(values);
    Change::Visible
}

fn store_value(state: &mut TestState, value: u32, _: &mut Tx) -> Change {
    state.applied.push(value);
    state.value = value;
    Change::Visible
}

fn count_tick(state: &mut TestState, _: &mut Tx) -> Tick {
    state.ticks += 1;
    ControlFlow::Continue(Change::Visible)
}

fn started(result: io::Result<Task>) -> Option<Task> {
    assert!(result.is_ok(), "the task starts");
    result.ok()
}

#[test]
fn applies_a_finished_result() {
    let (mut runtime, executor) = manual_runtime();
    let Some(_task) = started(runtime.state.background.run("work", || 42u32, store_value)) else {
        return;
    };
    assert_eq!(runtime.state.value, 0);
    executor.run_pending();
    assert_eq!(runtime.state.value, 0);
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 42);
    assert!(runtime.state.renders.load(Ordering::SeqCst) > renders);
}

#[test]
fn drop_before_start_skips_the_work() {
    let (mut runtime, executor) = manual_runtime();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let Some(task) = started(runtime.state.background.run(
        "work",
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            5u32
        },
        store_value,
    )) else {
        return;
    };
    drop(task);
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.state.value, 0);
}

#[test]
fn drop_while_the_result_is_queued_changes_nothing_and_requests_no_view_run() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(runtime.state.background.run("queued", || 5u32, store_value)) else {
        return;
    };
    executor.run_pending();
    drop(task);
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 0);
    assert_eq!(runtime.state.renders.load(Ordering::SeqCst), renders);
}

#[test]
fn replacing_a_handle_applies_only_the_newer_result() {
    let (mut runtime, executor) = manual_runtime();
    for value in [1u32, 2] {
        let task = started(
            runtime
                .state
                .background
                .run("work", move || value, store_value),
        );
        runtime.state.task = task;
        executor.run_pending();
    }
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, vec![2]);
}

#[test]
fn dropping_a_task_while_it_works_discards_its_result() {
    let mut runtime = runtime_with(Arc::new(ThreadExecutor));
    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel::<()>();
    let (discarded_tx, discarded_rx) = mpsc::channel::<()>();
    let task = started(runtime.state.background.run(
        "work",
        move || {
            started_tx.send(()).unwrap_or(());
            release_rx.recv().unwrap_or(());
            1u32
        },
        move |state, value, tx| {
            let _keeps_the_channel_open = &discarded_tx;
            store_value(state, value, tx)
        },
    ));
    assert!(started_rx.recv_timeout(SIGNAL_DEADLINE).is_ok());
    drop(task);
    assert!(release_tx.send(()).is_ok());
    assert_eq!(
        discarded_rx.recv_timeout(SIGNAL_DEADLINE),
        Err(RecvTimeoutError::Disconnected)
    );
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, Vec::<u32>::new());
}

#[test]
fn silent_results_and_ticks_do_not_run_the_view() {
    let (mut runtime, executor) = manual_runtime();
    let task = started(runtime.state.background.run(
        "work",
        || 3u32,
        |state, value, _| {
            state.value = value;
            Change::Silent
        },
    ));
    let ticks = started(runtime.state.background.every("tick", DELAY, |state, _| {
        state.ticks += 1;
        ControlFlow::Continue(Change::Silent)
    }));
    assert!(task.is_some() && ticks.is_some());
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!((runtime.state.value, runtime.state.ticks), (3, 1));
    assert_eq!(runtime.state.renders.load(Ordering::SeqCst), renders);
}

#[test]
fn listening_only_updates_the_ui_when_something_arrives() {
    let (mut runtime, executor) = manual_runtime();
    let (sender, receiver) = mpsc::channel();
    let task = started(
        runtime
            .state
            .background
            .listen("listen", receiver, store_values),
    );
    assert!(task.is_some());
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, Vec::<u32>::new());
    assert_eq!(runtime.state.renders.load(Ordering::SeqCst), renders);
    assert!(sender.send(7).is_ok() && sender.send(8).is_ok());
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert!(sender.send(9).is_ok());
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, vec![7, 8, 9]);
}

#[test]
fn listening_ends_when_nobody_can_send_any_more() {
    let (mut runtime, executor) = manual_runtime();
    let (sender, receiver) = mpsc::channel();
    let task = started(
        runtime
            .state
            .background
            .listen("listen", receiver, store_values),
    );
    assert!(sender.send(7).is_ok());
    drop(sender);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, vec![7]);
    assert!(!executor.pending_named("listen"));
    drop(task);
}

#[test]
fn a_dropped_listener_applies_nothing_more() {
    let (mut runtime, executor) = manual_runtime();
    let (sender, receiver) = mpsc::channel();
    let task = started(
        runtime
            .state
            .background
            .listen("listen", receiver, store_values),
    );
    drop(task);
    assert!(sender.send(7).is_ok());
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, Vec::<u32>::new());
    assert!(!executor.pending_named("listen"));
}

#[test]
fn a_listening_thread_sleeps_until_something_arrives_and_ends_with_its_sender() {
    let (sender, receiver) = mpsc::channel::<u32>();
    let (heard_tx, heard_rx) = mpsc::channel();
    let looks = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&looks);
    let listening = ThreadExecutor.listen(
        "listen",
        Box::new(move |wait| {
            counted.fetch_add(1, Ordering::SeqCst);
            match wait.receive(&receiver) {
                Ok(values) => {
                    let _ = heard_tx.send(values);
                    ControlFlow::Continue(())
                }
                Err(_) => ControlFlow::Break(()),
            }
        }),
    );
    assert!(listening.is_ok());
    assert_eq!(heard_rx.recv_timeout(DELAY), Err(RecvTimeoutError::Timeout));
    assert!(looks.load(Ordering::SeqCst) <= 1);
    assert!(sender.send(7).is_ok());
    assert_eq!(heard_rx.recv_timeout(SIGNAL_DEADLINE), Ok(vec![7]));
    drop(sender);
    assert_eq!(
        heard_rx.recv_timeout(SIGNAL_DEADLINE),
        Err(RecvTimeoutError::Disconnected)
    );
}

#[test]
fn every_stops_when_its_tick_says_so() {
    let (mut runtime, executor) = manual_runtime();
    let task = started(runtime.state.background.every("tick", DELAY, |state, _| {
        state.ticks += 1;
        ControlFlow::Break(Change::Visible)
    }));
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    assert_eq!(executor.pending(), 0);
    drop(task);
}

#[test]
fn spawned_work_runs_without_touching_the_state() {
    let (mut runtime, executor) = manual_runtime();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    let spawned = runtime.state.background.spawn("write", move || {
        counted.fetch_add(1, Ordering::SeqCst);
    });
    assert!(spawned.is_ok());
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.state.renders.load(Ordering::SeqCst), renders);
}

#[test]
fn detach_applies_the_result() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(
        runtime
            .state
            .background
            .run("detached", || 7u32, store_value),
    ) else {
        return;
    };
    task.detach();
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 7);
    assert_eq!(runtime.state.applied, vec![7]);
}

#[test]
fn run_after_does_nothing_before_its_delay_and_applies_at_it() {
    let (mut runtime, executor) = manual_runtime();
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let Some(_task) = started(runtime.state.background.run_after(
        "delayed",
        DELAY,
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            9u32
        },
        store_value,
    )) else {
        return;
    };
    executor.run_pending();
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 0);
    executor.advance(HALF_DELAY);
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    executor.advance(HALF_DELAY);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 9);
}

#[test]
fn a_debounce_runs_the_work_once_for_three_replaced_run_after_tasks() {
    let (mut runtime, executor) = manual_runtime();
    let calls = Arc::new(AtomicUsize::new(0));
    for value in [1u32, 2, 3] {
        let counted = Arc::clone(&calls);
        let Some(task) = started(runtime.state.background.run_after(
            "debounce",
            DELAY,
            move || {
                counted.fetch_add(1, Ordering::SeqCst);
                value
            },
            store_value,
        )) else {
            return;
        };
        runtime.state.task = Some(task);
        executor.advance(HALF_DELAY);
    }
    assert_eq!(calls.load(Ordering::SeqCst), 0);
    assert_eq!(runtime.state.value, 0);
    executor.advance(HALF_DELAY);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    runtime.frame(0.0);
    assert_eq!(runtime.state.value, 3);
}

#[test]
fn after_applies_after_its_delay() {
    let (mut runtime, executor) = manual_runtime();
    let Some(_task) = started(runtime.state.background.after("timer", DELAY, |state, _| {
        state.ticks += 1;
        Change::Visible
    })) else {
        return;
    };
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 0);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
}

#[test]
fn every_ticks_once_per_interval_and_stops_on_drop() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(runtime.state.background.every("tick", DELAY, count_tick)) else {
        return;
    };
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 0);
    executor.advance(DELAY);
    assert_eq!(runtime.state.ticks, 0);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    executor.advance(HALF_DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    executor.advance(HALF_DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 2);
    drop(task);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 2);
}

#[test]
fn every_stops_when_dropped_from_inside_its_own_tick() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(runtime.state.background.every("tick", DELAY, |state, _| {
        state.task = None;
        state.ticks += 1;
        ControlFlow::Continue(Change::Visible)
    })) else {
        return;
    };
    runtime.state.task = Some(task);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    assert!(runtime.state.task.is_none());
    assert_eq!(executor.pending(), 0);
    executor.advance(DELAY * 3);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
}

#[test]
fn every_never_piles_up_ticks_while_the_window_is_busy() {
    let (mut runtime, executor) = manual_runtime();
    let Some(_task) = started(runtime.state.background.every("tick", DELAY, count_tick)) else {
        return;
    };
    executor.advance(DELAY * 3);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    executor.advance(HALF_DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    executor.advance(HALF_DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 2);
}

#[test]
fn dropping_every_while_its_tick_is_queued_changes_nothing() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(runtime.state.background.every("tick", DELAY, count_tick)) else {
        return;
    };
    executor.advance(DELAY);
    drop(task);
    let renders = runtime.state.renders.load(Ordering::SeqCst);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 0);
    assert_eq!(runtime.state.renders.load(Ordering::SeqCst), renders);
}

struct FailingExecutor;

impl Executor for FailingExecutor {
    fn run_after(&self, _name: &'static str, _delay: Duration, _job: Job) -> io::Result<()> {
        Err(io::Error::other("no worker available"))
    }

    fn listen(&self, _name: &'static str, _listener: Listener) -> io::Result<()> {
        Err(io::Error::other("no thread available"))
    }
}

#[test]
fn an_executor_error_surfaces() {
    let runtime = runtime_with(Arc::new(FailingExecutor));
    let background = &runtime.state.background;
    let (_sender, receiver) = mpsc::channel();
    assert!(background.listen("listen", receiver, store_values).is_err());
    assert!(
        background
            .run("run", || (), |_, (), _| Change::Silent)
            .is_err()
    );
    assert!(
        background
            .run_after("run-after", DELAY, || (), |_, (), _| Change::Silent)
            .is_err()
    );
    assert!(
        background
            .after("after", DELAY, |_, _| Change::Silent)
            .is_err()
    );
    assert!(
        background
            .every("every", DELAY, |_, _| ControlFlow::Continue(Change::Silent))
            .is_err()
    );
}
