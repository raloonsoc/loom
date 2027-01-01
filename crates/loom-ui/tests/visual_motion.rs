use loom_ui::{menu_entrance, page_transition};
use rune::{App, AppSpec, El, Env, col, el};

const SIZE: (f32, f32) = (200.0, 100.0);
const TOLERANCE: f32 = 0.0001;

fn near(value: f32, expected: f32) {
    assert!(
        (value - expected).abs() <= TOLERANCE,
        "{value} != {expected}"
    );
}

fn entrances(page: u8) -> El {
    col()
        .child(page_transition(format!("page-{page}"), el()))
        .child(menu_entrance(el().key("menu").w(20.0).h(20.0)).absolute(0.0, 0.0))
}

#[test]
fn the_first_page_is_in_place_and_the_next_ones_rise_without_exit_or_replay()
-> Result<(), &'static str> {
    let mut runtime = App::new(AppSpec::without_init("entrances", SIZE, |page, _| {
        entrances(*page)
    }))
    .with_state(0)
    .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    let sample = |runtime: &rune::Runtime<u8>, key, seconds: f32, duration: f32, distance: f32| {
        let (rect, opacity) = runtime.presented(key).ok_or("entrance is missing")?;
        let remaining = (1.0 - seconds / duration).max(0.0).powi(5);
        assert!(
            (rect[1] - distance * remaining).abs() <= 1.0 / 64.0,
            "{key} at {seconds}: {rect:?} {opacity}"
        );
        near(opacity, 1.0 - remaining);
        Ok::<(), &'static str>(())
    };
    sample(&runtime, "page-0", 0.260, 0.260, 10.0)?;
    sample(&runtime, "menu", 0.0, 0.180, 8.0)?;

    runtime.update(|page, tx| {
        *page = 1;
        tx.animated();
    });
    runtime.frame(0.0);
    assert!(runtime.presented("page-0").is_none());
    sample(&runtime, "page-1", 0.0, 0.260, 10.0)?;
    let mut elapsed = 0.0;
    for next in [0.09, 0.13, 0.179, 0.180, 0.259, 0.260] {
        runtime.frame(f64::from(next - elapsed));
        elapsed = next;
        sample(&runtime, "page-1", next, 0.260, 10.0)?;
        sample(&runtime, "menu", next, 0.180, 8.0)?;
        runtime.update(|_, _| {});
        runtime.frame(0.0);
        sample(&runtime, "page-1", next, 0.260, 10.0)?;
    }
    runtime.frame(0.02);
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);
    Ok(())
}

#[test]
fn reduced_motion_lands_entrances_immediately() -> Result<(), &'static str> {
    let mut runtime = App::new(AppSpec::without_init("entrances", SIZE, |page, _| {
        entrances(*page)
    }))
    .with_state(0)
    .headless_runtime(SIZE, Env::default());
    runtime.set_system_reduced_motion(true);
    runtime.frame(0.0);
    for key in ["menu", "page-0"] {
        let (rect, opacity) = runtime.presented(key).ok_or("entrance is missing")?;
        near(rect[1], 0.0);
        near(opacity, 1.0);
    }
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);
    Ok(())
}

#[test]
fn menu_stops_requesting_frames_at_the_end_of_its_own_entrance() {
    let mut runtime = App::new(AppSpec::without_init("menu", SIZE, |(), _| {
        menu_entrance(el().key("menu").size(20.0, 20.0))
    }))
    .with_state(())
    .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    runtime.frame(0.09);
    runtime.frame(0.089);
    assert!(runtime.animating());
    runtime.frame(0.001);
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);
}
