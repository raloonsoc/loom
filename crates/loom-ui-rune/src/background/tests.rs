use std::io;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use super::manual::ManualExecutor;
use super::{Background, Executor, Job, Task};

const SIZE: (f32, f32) = (10.0, 10.0);
const DELAY: Duration = Duration::from_millis(100);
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

fn started(result: io::Result<Task>) -> Option<Task> {
    assert!(result.is_ok(), "the task starts");
    result.ok()
}

#[test]
fn applies_a_finished_result() {
    let (mut runtime, executor) = manual_runtime();
    let Some(_task) = started(runtime.state.background.run(
        "work",
        || 42u32,
        |state, value, _| state.value = value,
    )) else {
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
        |state, value, _| state.value = value,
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
    let Some(task) = started(runtime.state.background.run(
        "queued",
        || 5u32,
        |state, value, _| state.value = value,
    )) else {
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
    let older_work = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&older_work);
    let Some(older) = started(runtime.state.background.run_after(
        "older",
        DELAY,
        move || {
            counted.fetch_add(1, Ordering::SeqCst);
            1u32
        },
        |state, value, _| {
            state.applied.push(value);
            state.value = value;
        },
    )) else {
        return;
    };
    runtime.state.task = Some(older);
    executor.run_pending();
    let Some(newer) = started(runtime.state.background.run(
        "newer",
        || 2u32,
        |state, value, _| {
            state.applied.push(value);
            state.value = value;
        },
    )) else {
        return;
    };
    runtime.state.task = Some(newer);
    executor.run_pending();
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, vec![2]);
    assert_eq!(runtime.state.value, 2);
    executor.advance(DELAY);
    assert_eq!(older_work.load(Ordering::SeqCst), 0);
    runtime.frame(0.0);
    assert_eq!(runtime.state.applied, vec![2]);
    assert_eq!(runtime.state.value, 2);
}

#[test]
fn detach_applies_the_result() {
    let (mut runtime, executor) = manual_runtime();
    let Some(task) = started(runtime.state.background.run(
        "detached",
        || 7u32,
        |state, value, _| {
            state.applied.push(value);
            state.value = value;
        },
    )) else {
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
        |state, value, _| state.value = value,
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
            |state, value, _| state.value = value,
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
    let Some(_task) = started(
        runtime
            .state
            .background
            .after("timer", DELAY, |state, _| state.ticks += 1),
    ) else {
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
    let Some(task) = started(
        runtime
            .state
            .background
            .every("tick", DELAY, |state, _| state.ticks += 1),
    ) else {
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
    })) else {
        return;
    };
    runtime.state.task = Some(task);
    executor.advance(DELAY);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
    assert!(runtime.state.task.is_none());
    executor.advance(DELAY * 3);
    runtime.frame(0.0);
    assert_eq!(runtime.state.ticks, 1);
}

#[test]
fn every_never_piles_up_ticks_while_the_window_is_busy() {
    let (mut runtime, executor) = manual_runtime();
    let Some(_task) = started(
        runtime
            .state
            .background
            .every("tick", DELAY, |state, _| state.ticks += 1),
    ) else {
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
    let Some(task) = started(
        runtime
            .state
            .background
            .every("tick", DELAY, |state, _| state.ticks += 1),
    ) else {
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
}

#[test]
fn an_executor_error_surfaces() {
    let runtime = runtime_with(Arc::new(FailingExecutor));
    let background = &runtime.state.background;
    assert!(background.run("run", || (), |_, (), _| {}).is_err());
    assert!(
        background
            .run_after("run-after", DELAY, || (), |_, (), _| {})
            .is_err()
    );
    assert!(background.after("after", DELAY, |_, _| {}).is_err());
    assert!(background.every("every", DELAY, |_, _| {}).is_err());
}
