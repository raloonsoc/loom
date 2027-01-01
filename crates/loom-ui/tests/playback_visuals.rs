use std::cell::Cell;
use std::time::{Duration, UNIX_EPOCH};

use loom_domain::PlaybackState;
use loom_ui::{DARK, Marquee, playing_mark};
use rune::{App, AppSpec, Cx, El, Env, Runtime, TextStyle, col};

const SIZE: (f32, f32) = (200.0, 100.0);
const TITLE: &str = "A long song title\nwith a second line that will scroll";
const STYLE: TextStyle = TextStyle::new(14.0, 400.0);
const PHASES: [f32; 3] = [0.0, 0.3, 0.55];
const BAR_PERIOD_SECONDS: f64 = 0.9;
const BAR_STEPS: f64 = 22.0;
const HALF_A_POSE: f32 = 0.6;

struct Playback {
    state: PlaybackState,
    marquee: Marquee,
    title: &'static str,
    show_bars: bool,
    second_bar_mounted: bool,
    builds: Cell<usize>,
}

fn view(playback: &Playback, cx: &mut Cx<Playback>) -> El {
    playback.builds.set(playback.builds.get() + 1);
    let mut frame = col();
    if playback.show_bars {
        frame = frame.child(playing_mark("first", playback.state, &DARK, cx));
        if playback.second_bar_mounted {
            frame = frame.child(playing_mark("second", playback.state, &DARK, cx));
        }
    }
    frame.child(
        playback
            .marquee
            .render(playback.title, STYLE, DARK.text, playback.state, cx)
            .w(100.0),
    )
}

fn runtime(reduced: bool, show_bars: bool) -> Runtime<Playback> {
    let mut runtime = App::new(AppSpec::without_init("playback", SIZE, view))
        .with_state(Playback {
            state: PlaybackState::Playing,
            marquee: Marquee::new("title"),
            title: TITLE,
            show_bars,
            second_bar_mounted: false,
            builds: Cell::new(0),
        })
        .headless_runtime(SIZE, Env::default());
    runtime.set_wall_time(UNIX_EPOCH);
    runtime.window_focus(true);
    runtime.set_system_reduced_motion(reduced);
    runtime.frame(0.0);
    runtime
}

fn height(runtime: &Runtime<Playback>, mark: &str, bar: usize) -> Result<f32, &'static str> {
    runtime
        .presented(&format!("{mark}/playing-bar-{bar}"))
        .map(|(rect, _)| rect[3])
        .ok_or("playing bar is missing")
}

fn shown_height(runtime: &Runtime<Playback>, mark: &str, bar: usize) -> Result<f32, &'static str> {
    let inside = format!("{mark}/playing-bar-{bar}/");
    let mut shown = runtime
        .elements()
        .into_iter()
        .filter(|element| element.path.contains(&inside) && element.opacity > 0.5)
        .map(|element| element.rect[3]);
    let height = shown.next().ok_or("no height of the bar is shown")?;
    match shown.next() {
        Some(_) => Err("two heights of the bar are shown"),
        None => Ok(height),
    }
}

fn dances_at(runtime: &Runtime<Playback>, mark: &str, progress: f32) -> Result<(), &'static str> {
    for (bar, phase) in PHASES.into_iter().enumerate() {
        let expected = 7.0 - 4.0 * (std::f32::consts::TAU * (progress + phase)).cos();
        let shown = shown_height(runtime, mark, bar)?;
        assert!(
            (shown - expected).abs() <= HALF_A_POSE,
            "{mark} bar {bar} at {progress}: {shown} != {expected}"
        );
    }
    Ok(())
}

fn close(value: f32, expected: f32) {
    assert!(
        (value - expected).abs() <= 1.0 / 64.0,
        "{value} != {expected}"
    );
}

#[test]
fn bars_share_one_phase_and_rest_when_paused() -> Result<(), &'static str> {
    let mut runtime = runtime(false, true);
    let next = runtime.next_wake().ok_or("missing playing mark wake")?;
    assert!((next.as_secs_f64() - BAR_PERIOD_SECONDS / BAR_STEPS).abs() < 0.000_1);
    dances_at(&runtime, "first", 0.0)?;
    let builds = runtime.state.builds.get();
    runtime.frame(0.2);
    dances_at(&runtime, "first", 0.2 / 0.9)?;
    assert_eq!(runtime.state.builds.get(), builds);

    runtime.update(|playback, _| playback.second_bar_mounted = true);
    let mut elapsed = 0.2;
    for (seconds, progress) in [(0.45, 0.5), (0.858, 0.858 / 0.9), (0.9, 0.0)] {
        runtime.frame(seconds - elapsed);
        elapsed = seconds;
        dances_at(&runtime, "first", progress)?;
        dances_at(&runtime, "second", progress)?;
    }
    runtime.update(|playback, _| playback.state = PlaybackState::Paused);
    runtime.frame(0.0);
    for (bar, expected) in [6.0, 10.0, 7.0].into_iter().enumerate() {
        close(height(&runtime, "first", bar)?, expected);
    }
    assert_eq!(runtime.next_wake(), None);
    assert!(!runtime.animating());
    Ok(())
}

#[test]
fn reduced_motion_holds_the_bars_at_phase_zero_and_removes_the_strip() -> Result<(), &'static str> {
    let runtime = runtime(true, true);
    assert!(runtime.find("title/title-strip").is_none());
    dances_at(&runtime, "first", 0.0)?;
    assert_eq!(runtime.next_wake(), None);
    assert!(!runtime.animating());
    Ok(())
}

#[test]
fn marquee_waits_then_scrolls_and_restarts_on_title_change() -> Result<(), &'static str> {
    let mut runtime = runtime(false, false);
    let x = |rt: &Runtime<Playback>| {
        rt.presented("title-strip")
            .map(|(r, _)| r[0])
            .ok_or("strip missing")
    };
    let start = x(&runtime)?;
    let pause = Duration::from_secs(2);
    runtime.frame(pause.as_secs_f64());
    close(x(&runtime)?, start);
    let (strip, _) = runtime.presented("title-strip").ok_or("strip missing")?;
    let travel = strip[2];
    let full_glide = f64::from(travel) / 28.0;
    let before_end = 1.0 / 30.0;
    let builds = runtime.state.builds.get();
    runtime.frame(full_glide / 2.0);
    close(x(&runtime)?, start - travel / 2.0);
    assert_eq!(runtime.state.builds.get(), builds);
    runtime.frame(full_glide / 2.0 - before_end);
    close(x(&runtime)?, start - travel + 28.0 / 30.0);
    runtime.frame(before_end + 0.000_1);
    runtime.frame(0.0);
    close(x(&runtime)?, start);
    runtime.frame(1.0);
    close(x(&runtime)?, start);
    runtime.frame(1.5);
    close(x(&runtime)?, start - 14.0);
    runtime.update(|playback, _| {
        playback.title = "Another long song title that should begin at the left edge";
    });
    runtime.frame(0.0);
    close(x(&runtime)?, start);
    runtime.window_focus(false);
    runtime.frame(0.0);
    assert!(runtime.find("title-strip").is_none());
    assert_eq!(runtime.next_wake(), None);
    assert!(!runtime.animating());
    Ok(())
}

#[test]
fn short_titles_and_paused_marquees_go_idle() {
    let mut runtime = runtime(false, false);
    assert!(runtime.presented("title-strip").is_some());
    runtime.update(|state, _| state.state = PlaybackState::Paused);
    runtime.frame(0.0);
    assert!(runtime.presented("title-strip").is_none());
    assert_eq!(runtime.next_wake(), None);
    assert!(!runtime.animating());

    runtime.update(|state, _| {
        state.state = PlaybackState::Playing;
        state.title = "Short";
    });
    runtime.frame(0.0);
    assert!(runtime.presented("title-strip").is_none());
    assert_eq!(runtime.next_wake(), None);
    assert!(!runtime.animating());
}
