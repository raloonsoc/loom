use loom_ui_rune::{menu_entrance, page_transition};
use rune::{App, AppSpec, Cx, El, Env, col, el};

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
        .child(menu_entrance("menu", el().w(20.0).h(20.0)).absolute(0.0, 0.0))
}

#[test]
fn first_frame_and_background_pages_rise_without_exit_or_replay() -> Result<(), &'static str> {
    let mut runtime = App::new(AppSpec::without_init("entrances", SIZE, |page, _| {
        entrances(*page)
    }))
    .with_state(0)
    .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    let sample = |runtime: &rune::Runtime<u8>, key, seconds: f32, duration: f32, distance: f32| {
        let (rect, opacity) = runtime.presented(key).ok_or("entrance is missing")?;
        let remaining = (1.0 - seconds / duration).max(0.0).powi(5);
        assert!((rect[1] - distance * remaining).abs() <= 1.0 / 64.0);
        near(opacity, 1.0 - remaining);
        Ok::<(), &'static str>(())
    };
    sample(&runtime, "page-0", 0.0, 0.260, 10.0)?;
    sample(&runtime, "menu", 0.0, 0.180, 8.0)?;
    let mut elapsed = 0.0;
    for next in [0.09, 0.13, 0.179, 0.180, 0.259, 0.260] {
        runtime.frame(f64::from(next - elapsed));
        elapsed = next;
        sample(&runtime, "page-0", next, 0.260, 10.0)?;
        sample(&runtime, "menu", next, 0.180, 8.0)?;
    }
    runtime.frame(0.02);
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);

    runtime.update(|page, _| *page = 1);
    runtime.frame(0.0);
    assert!(runtime.presented("page-0").is_none());
    sample(&runtime, "page-1", 0.0, 0.260, 10.0)?;
    runtime.frame(0.13);
    sample(&runtime, "page-1", 0.13, 0.260, 10.0)?;
    runtime.update(|_, _| {});
    runtime.frame(0.0);
    sample(&runtime, "page-1", 0.13, 0.260, 10.0)?;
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

fn hover_card(cx: &Cx<()>) -> El {
    col().child(
        loom_ui_rune::hover_card(
            el().w(100.0)
                .h(50.0)
                .focusable(true)
                .child(el().key("card-content").size(10.0, 10.0)),
            1.0,
            loom_ui_rune::DARK.accent,
            loom_ui_rune::DARK.glass_edge,
            cx,
        )
        .key("card"),
    )
}

fn hover_alpha(runtime: &mut rune::Runtime<()>, dt: f64) -> Result<f32, &'static str> {
    runtime
        .frame_snapshot(dt)
        .snapshot
        .commands
        .into_iter()
        .find_map(|command| {
            if let rune::PaintCommand::Fill { color, .. } = command {
                Some(color.a)
            } else {
                None
            }
        })
        .ok_or("hover paint is missing")
}

#[test]
fn the_card_border_takes_layout_space() {
    let mut runtime = App::new(AppSpec::without_init("hover", SIZE, |(), cx| {
        hover_card(cx)
    }))
    .with_state(())
    .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    assert_eq!(
        runtime
            .presented("card-content")
            .map(|(rect, _)| (rect[0], rect[1])),
        Some((1.0, 1.0))
    );
}

#[test]
fn hover_reverses_from_the_shown_level_and_settles_without_wakes() -> Result<(), &'static str> {
    let mut runtime = App::new(AppSpec::without_init("hover", SIZE, |(), cx| {
        hover_card(cx)
    }))
    .with_state(())
    .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    runtime.pointer_move(10.0, 10.0);
    runtime.frame(0.0);
    let shown = hover_alpha(&mut runtime, 0.045)?;
    near(shown, 0.09 * (1.0 - 0.75_f32.powi(5)));
    runtime.pointer_move(150.0, 75.0);
    near(hover_alpha(&mut runtime, 0.0)?, shown);
    near(hover_alpha(&mut runtime, 0.09)?, shown * 0.5_f32.powi(5));
    runtime.frame(0.089);
    assert!(runtime.animating());
    runtime.frame(0.001);
    runtime.frame(0.02);
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);
    Ok(())
}

#[test]
fn menu_stops_requesting_frames_at_the_end_of_its_own_entrance() {
    let mut runtime = App::new(AppSpec::without_init("menu", SIZE, |(), _| {
        menu_entrance("menu", el().size(20.0, 20.0))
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

#[test]
fn keyboard_focus_leaves_the_card_unlit_and_reduced_motion_snaps_hover() -> Result<(), &'static str>
{
    let mut runtime = App::new(AppSpec::without_init("hover", SIZE, |(), cx| {
        hover_card(cx)
    }))
    .with_state(())
    .headless_runtime(SIZE, Env::default());
    runtime.set_system_reduced_motion(true);
    runtime.frame(0.0);
    runtime.key(rune::KeyEvent {
        key: rune::Key::Tab,
        mods: rune::Mods::default(),
    });
    let focus = runtime.frame_snapshot(0.0);
    assert_eq!(runtime.presented_focus_key(), Some("card"));
    assert!(!focus.snapshot.commands.into_iter().any(|command| {
        matches!(command, rune::PaintCommand::Fill { key: Some(key), .. } if &*key == "card")
    }));
    runtime.pointer_move(10.0, 10.0);
    let hover = runtime.frame_snapshot(0.0);
    let expected = rune::Color::from(loom_ui_rune::Rgba {
        a: 0.09,
        ..loom_ui_rune::DARK.accent
    });
    let fill = hover
        .snapshot
        .commands
        .iter()
        .find_map(|command| match command {
            rune::PaintCommand::Fill {
                key: Some(key),
                color,
                ..
            } if &**key == "card" => Some(*color),
            _ => None,
        })
        .ok_or("hover paint is missing")?;
    near(fill.a, expected.a);
    near(fill.r, expected.r);
    near(fill.g, expected.g);
    near(fill.b, expected.b);
    let border = hover
        .snapshot
        .commands
        .iter()
        .find_map(|command| match command {
            rune::PaintCommand::Border { color, .. } => Some(*color),
            _ => None,
        })
        .ok_or("hover border is missing")?;
    near(border.a, loom_ui_rune::DARK.glass_edge.a);
    assert!(!runtime.animating());
    assert_eq!(runtime.next_wake(), None);
    Ok(())
}
