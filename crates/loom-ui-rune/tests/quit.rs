use std::sync::mpsc;
use std::time::{Duration, Instant};

use loom_domain::WindowMaterial;
use loom_ui_rune::{SaveJob, Shell, app};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, Shell as RuneShell};

const WINDOW_SIZE: (f32, f32) = (1280.0, 800.0);
const FRAME_STEP: f64 = 1.0 / 60.0;
const POLL_INTERVAL: Duration = Duration::from_millis(5);
const PRE_RELEASE_SETTLE: Duration = Duration::from_millis(100);
const SIGNAL_DEADLINE: Duration = Duration::from_secs(1);
const QUIT_DEADLINE: Duration = Duration::from_millis(500);

struct SlowSave {
    job: SaveJob,
    started: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
    finished: mpsc::Receiver<()>,
}

fn slow_save() -> SlowSave {
    let (started_tx, started) = mpsc::channel::<()>();
    let (release, release_rx) = mpsc::channel::<()>();
    let (finished_tx, finished) = mpsc::channel::<()>();
    let job: SaveJob = Box::new(move || {
        started_tx.send(()).unwrap_or(());
        release_rx.recv().unwrap_or(());
        finished_tx.send(()).unwrap_or(());
    });
    SlowSave {
        job,
        started,
        release,
        finished,
    }
}

fn runtime(save: Option<SaveJob>) -> Runtime<Shell> {
    let mut runtime =
        app(WindowMaterial::Opaque, save).headless_runtime(WINDOW_SIZE, Env::default());
    runtime.set_key_platform(KeyPlatform::Mac);
    runtime.frame(0.0);
    runtime
}

fn quit_shortcut() -> KeyEvent {
    KeyEvent {
        key: Key::Command('q'),
        mods: Mods {
            cmd: true,
            ..Mods::default()
        },
    }
}

fn wait_for_shell_request(runtime: &mut Runtime<Shell>, deadline: Duration) -> Option<RuneShell> {
    let until = Instant::now() + deadline;
    while Instant::now() < until {
        runtime.frame(FRAME_STEP);
        if let Some(request) = runtime.take_shell_request() {
            return Some(request);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    None
}

fn settle_without_shell_request(runtime: &mut Runtime<Shell>, span: Duration) -> bool {
    let until = Instant::now() + span;
    while Instant::now() < until {
        runtime.frame(FRAME_STEP);
        if runtime.take_shell_request().is_some() {
            return false;
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    true
}

#[test]
fn the_quit_shortcut_quits_when_there_is_nothing_to_save() {
    let mut runtime = runtime(None);
    runtime.key(quit_shortcut());
    runtime.frame(0.0);
    assert_eq!(runtime.take_shell_request(), Some(RuneShell::Quit));
}

#[test]
fn the_quit_shortcut_waits_for_a_pending_save() {
    let slow = slow_save();
    let mut runtime = runtime(Some(slow.job));
    runtime.key(quit_shortcut());
    runtime.frame(0.0);
    assert!(
        slow.started.recv_timeout(SIGNAL_DEADLINE).is_ok(),
        "the save job started"
    );
    assert!(!runtime.window_closed());
    assert!(
        settle_without_shell_request(&mut runtime, PRE_RELEASE_SETTLE),
        "nothing quits before the save is released"
    );

    assert!(slow.release.send(()).is_ok());
    assert!(
        slow.finished.recv_timeout(SIGNAL_DEADLINE).is_ok(),
        "the save job finished"
    );
    assert_eq!(
        wait_for_shell_request(&mut runtime, QUIT_DEADLINE),
        Some(RuneShell::Quit)
    );
}
