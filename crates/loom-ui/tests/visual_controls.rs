use loom_domain::{AccentColor, Rating, WindowMaterial};
use loom_ui::{
    ActiveTheme, Appearance, Choice, ContrastLevel, DARK, LineSlider, LineSliderEvent, SliderRange,
    rating_stars, segmented,
};
use rune::{App, AppSpec, Cx, El, Env, Key, KeyEvent, Mods, col};

const SIZE: (f32, f32) = (100.0, 100.0);
const SLIDER_KEY: &str = "volume";

fn light() -> ActiveTheme {
    ActiveTheme::new(
        Appearance::Light,
        WindowMaterial::Opaque,
        AccentColor::Theme,
        ContrastLevel::Standard,
    )
}

struct Controls {
    range: SliderRange,
    value: f32,
    disabled: bool,
    events: Vec<LineSliderEvent>,
    rating: Rating,
    row_clicks: usize,
}

fn view(state: &Controls, _: &mut Cx<Controls>) -> El {
    col()
        .child(
            LineSlider {
                range: state.range,
                value: state.value,
                disabled: state.disabled,
            }
            .render(
                SLIDER_KEY,
                "Volume",
                &DARK,
                |state: &mut Controls, event, _| {
                    if let LineSliderEvent::Change(value) = event {
                        state.value = value;
                    }
                    state.events.push(event);
                },
            ),
        )
        .child(
            col()
                .on_press(|state: &mut Controls| state.row_clicks += 1)
                .child(rating_stars(
                    "rating",
                    state.rating,
                    16.0,
                    &DARK,
                    |state: &mut Controls, rating, _| {
                        state.rating = rating;
                    },
                )),
        )
}

fn runtime() -> Result<rune::Runtime<Controls>, &'static str> {
    let range = SliderRange::new(0.0, 100.0, Some(1.0)).ok_or("invalid slider range")?;
    let mut runtime = App::new(AppSpec::without_init("controls", SIZE, view))
        .with_state(Controls {
            range,
            value: 0.0,
            disabled: false,
            events: Vec::new(),
            rating: Rating::Four,
            row_clicks: 0,
        })
        .headless_runtime(SIZE, Env::default());
    runtime.frame(0.0);
    Ok(runtime)
}

#[test]
fn slider_jumps_and_drags_with_a_stationary_fill_and_takes_no_keys() -> Result<(), &'static str> {
    let mut runtime = runtime()?;
    runtime.pointer_down(24.0, 8.0);
    runtime.frame(0.0);
    assert_eq!(runtime.state.events, [LineSliderEvent::Change(24.0)]);
    runtime.pointer_move(76.0, 8.0);
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented("line-fill").map(|(r, _)| r[2]),
        Some(76.0)
    );
    runtime.pointer_up(76.0, 8.0);
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.events.last(),
        Some(&LineSliderEvent::Release(76.0))
    );
    runtime.key(KeyEvent {
        key: Key::PageDown,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.events.last(),
        Some(&LineSliderEvent::Release(76.0)),
        "the arrow and page keys stay with the page"
    );
    runtime.key(KeyEvent {
        key: Key::Tab,
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert_ne!(runtime.presented_focus_key(), Some(SLIDER_KEY));
    runtime.update(|state, _| {
        state.disabled = true;
        state.events.clear();
    });
    runtime.frame(0.0);
    runtime.pointer_down(10.0, 8.0);
    runtime.pointer_up(10.0, 8.0);
    runtime.frame(0.0);
    assert_eq!(runtime.state.events, []);
    assert!(!runtime.animating());
    Ok(())
}

#[test]
fn rating_stars_select_and_clear_without_pressing_the_row() -> Result<(), &'static str> {
    let mut runtime = runtime()?;
    runtime
        .try_click("rating/rating-4")
        .map_err(|_| "fourth star is missing")?;
    assert_eq!(runtime.state.rating, Rating::Unrated);
    runtime
        .try_click("rating/rating-2")
        .map_err(|_| "second star is missing")?;
    assert_eq!(runtime.state.rating, Rating::Two);
    assert_eq!(runtime.state.row_clicks, 0);
    Ok(())
}

#[test]
fn accessible_slider_adjustments_and_cancellation_keep_the_last_valid_value()
-> Result<(), &'static str> {
    use rune::a11y::{Action, ActionData};

    let mut runtime = runtime()?;
    assert!(runtime.accessibility_action(
        SLIDER_KEY,
        Action::SetValue,
        Some(ActionData::NumericValue(23.6))
    ));
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.events,
        [
            LineSliderEvent::Change(24.0),
            LineSliderEvent::Release(24.0)
        ]
    );
    assert!(runtime.accessibility_action(SLIDER_KEY, Action::Increment, None));
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.events.last(),
        Some(&LineSliderEvent::Release(25.0))
    );

    runtime.pointer_down(40.0, 8.0);
    runtime.frame(0.0);
    runtime.pointer_move(60.0, 8.0);
    runtime.frame(0.0);
    runtime.cancel_pointer();
    runtime.frame(0.0);
    assert_eq!(
        runtime.state.events.last(),
        Some(&LineSliderEvent::Release(60.0))
    );

    runtime.update(|state, _| state.disabled = true);
    runtime.frame(0.0);
    assert!(!runtime.accessibility_action(SLIDER_KEY, Action::Increment, None));
    assert_eq!(
        runtime.state.events.last(),
        Some(&LineSliderEvent::Release(60.0))
    );
    Ok(())
}

#[test]
fn segmented_control_selects_choices_through_keyed_segments() {
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    enum Mode {
        Alpha,
        Beta,
    }

    #[derive(Default)]
    struct Picker {
        mode: Option<Mode>,
        clicks: Vec<Mode>,
    }

    fn view(state: &Picker, _: &mut Cx<Picker>) -> El {
        let selected = state.mode.unwrap_or(Mode::Alpha);
        col().child(segmented::<Picker, Mode>(
            [
                Choice {
                    value: Mode::Alpha,
                    id: "seg-alpha",
                    label: "Alpha",
                },
                Choice {
                    value: Mode::Beta,
                    id: "seg-beta",
                    label: "Beta",
                },
            ],
            selected,
            &light(),
            1.0,
            |state: &mut Picker, mode, _| {
                state.mode = Some(mode);
                state.clicks.push(mode);
            },
        ))
    }

    let mut runtime = App::new(AppSpec::without_init("segmented", (200.0, 60.0), view))
        .with_state(Picker::default())
        .headless_runtime((200.0, 60.0), Env::default());
    runtime.frame(0.0);
    assert_eq!(
        runtime.presented("seg-alpha").map(|(rect, _)| rect[3]),
        Some(30.0)
    );
    runtime
        .try_click("seg-beta")
        .map_err(|_| "beta segment is missing")
        .unwrap_or(());
    runtime.frame(0.0);
    assert_eq!(runtime.state.mode, Some(Mode::Beta));
    assert_eq!(runtime.state.clicks, [Mode::Beta]);
    let beta_fill = runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some("seg-beta"))
        .map(|element| element.fill);
    assert_eq!(beta_fill, Some(rune::Color::WHITE));
    runtime
        .try_click("seg-alpha")
        .map_err(|_| "alpha segment is missing")
        .unwrap_or(());
    runtime.frame(0.0);
    assert_eq!(runtime.state.mode, Some(Mode::Alpha));
    assert_eq!(runtime.state.clicks, [Mode::Beta, Mode::Alpha]);
}
