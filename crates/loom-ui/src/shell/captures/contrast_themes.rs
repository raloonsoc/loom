use loom_domain::ContrastPreference;
use rune::{Color, Runtime, SystemContrast};

use super::*;
use crate::shell::test_support::{border_color, runtime_on_frame, settle};
use crate::shell::title_bar::window_frame::WindowFrame;
use crate::theme::contrast_samples::{aquatic, belongs, desert, same_color};

const MAX_REPORTED: usize = 12;
const HOVERED: [&str; 6] = [
    "toggle-sidebar",
    "sidebar-search",
    "sidebar-settings",
    "title-bar-refresh",
    "album-layout-list",
    FIRST_ALBUM,
];
const HOVER_SCENES: [&str; 4] = [
    ALBUMS.name,
    LISTEN_NOW.name,
    PLAYLIST.name,
    SETTINGS_LIBRARY.name,
];
const HOVER_SETTLED: f64 = 1.0;
const PIXEL_BYTES: usize = 4;
const MIN_BORDER_PIXELS: usize = 24;
const SELECTED_VIEW: &str = "sidebar-albums";
const NOTE: &str = "Your system's contrast theme sets the colors";

fn open(
    capture: Capture,
    route: fn(&mut Shell),
    theme: SystemContrast,
    preference: ContrastPreference,
) -> Runtime<Shell> {
    let (app, executor) = app(capture);
    let mut runtime = app.headless_runtime(
        (f32::from(capture.width), f32::from(capture.height)),
        Env::default(),
    );
    runtime.state.settings.contrast = preference;
    runtime.set_system_contrast(Some(theme));
    runtime.set_system_increased_contrast(true);
    route(&mut runtime.state);
    runtime.set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    runtime.frame(0.0);
    settle_capture(&mut runtime, &executor);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    runtime
}

fn foreign_colors(runtime: &Runtime<Shell>, theme: &SystemContrast) -> Vec<String> {
    let allowed = |color: Color| color.a <= f32::EPSILON || belongs(color, theme);
    let solid = |opacity: f32| opacity <= f32::EPSILON || (opacity - 1.0).abs() <= f32::EPSILON;
    runtime
        .elements()
        .into_iter()
        .filter(|element| !element.exiting)
        .flat_map(|element| {
            let painted = [
                ("fill", Some(element.fill)),
                ("shown fill", element.effective_fill),
                ("border", element.border_color),
                ("text", element.text_color),
            ];
            let mut found: Vec<String> = painted
                .into_iter()
                .filter_map(|(part, color)| color.map(|color| (part, color)))
                .filter(|&(_, color)| !allowed(color))
                .map(|(part, color)| format!("{} {part} {color:?}", element.path))
                .collect();
            if !solid(element.opacity) {
                found.push(format!("{} opacity {}", element.path, element.opacity));
            }
            found
        })
        .collect()
}

#[test]
fn every_screen_only_paints_the_colours_of_the_contrast_theme() {
    for (capture, route) in captures().filter(|(capture, _)| capture.appearance == Theme::Light) {
        for theme in [aquatic(), desert()] {
            let runtime = open(capture, route, theme, ContrastPreference::System);
            let foreign = foreign_colors(&runtime, &theme);
            assert!(
                foreign.is_empty(),
                "{} paints {} foreign colours:\n{}",
                capture.name(),
                foreign.len(),
                foreign
                    .iter()
                    .take(MAX_REPORTED)
                    .cloned()
                    .collect::<Vec<_>>()
                    .join("\n")
            );
        }
    }
}

#[test]
fn choosing_a_contrast_keeps_the_colours_of_loom() {
    let Some((capture, route)) = captures().find(|(capture, _)| capture.scene.name == ALBUMS.name)
    else {
        unreachable!("the albums capture is registered");
    };
    for preference in [ContrastPreference::Standard, ContrastPreference::Increased] {
        let runtime = open(capture, route, desert(), preference);
        assert_ne!(foreign_colors(&runtime, &desert()), Vec::<String>::new());
    }
}

fn scene(name: &str) -> (Capture, fn(&mut Shell)) {
    let Some(found) = captures().find(|(capture, _)| capture.scene.name == name) else {
        unreachable!("{name} is registered");
    };
    found
}

fn opened(name: &str, theme: SystemContrast) -> Runtime<Shell> {
    let (capture, route) = scene(name);
    open(capture, route, theme, ContrastPreference::System)
}

fn hover(runtime: &mut Runtime<Shell>, [x, y, width, height]: [f32; 4]) {
    runtime.pointer_move(x + width / 2.0, y + height / 2.0);
    settle(runtime);
}

fn assert_only_theme_colors(runtime: &Runtime<Shell>, theme: &SystemContrast, state: &str) {
    assert_eq!(
        foreign_colors(runtime, theme),
        Vec::<String>::new(),
        "{state}"
    );
}

fn highlighted_pixels(frame: &RgbaFrame, [x, y, width, height]: [f32; 4], color: Color) -> usize {
    let inside = |at: usize, start: f32, length: f32| {
        u16::try_from(at).is_ok_and(|at| (start..start + length).contains(&f32::from(at)))
    };
    let columns = usize::try_from(frame.width).unwrap_or_default().max(1);
    frame
        .bytes
        .as_chunks::<PIXEL_BYTES>()
        .0
        .iter()
        .enumerate()
        .filter(|(at, _)| inside(at % columns, x, width) && inside(at / columns, y, height))
        .filter(|(_, pixel)| {
            same_color(
                Color::srgba_u8(pixel[0], pixel[1], pixel[2], pixel[3]),
                color,
            )
        })
        .count()
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the Windows software GPU can crash the test process"
)]
fn the_pointer_marks_what_it_is_over_with_a_border() -> TestResult {
    let theme = desert();
    let (capture, route) = scene(ALBUMS.name);
    let (app, executor) = app(capture);
    let config = HeadlessStepperConfig::default()
        .size(f32::from(capture.width), f32::from(capture.height))
        .scale(1.0);
    let mut stepper = match HeadlessStepper::new(app, config) {
        Ok(stepper) => stepper,
        Err(error) if !cfg!(target_os = "macos") && rune::gpu::is_missing_adapter_error(&error) => {
            return Ok(());
        }
        Err(error) => return Err(io::Error::other(error).into()),
    };
    stepper.runtime_mut().set_system_contrast(Some(theme));
    route(&mut stepper.runtime_mut().state);
    settle_stepper(&mut stepper, &executor)?;

    for key in HOVERED {
        let Some((rect, _)) = stepper.runtime_mut().presented(key) else {
            unreachable!("{key} is on screen");
        };
        let marked = |stepper: &mut HeadlessStepper<Shell>, x: f32, y: f32| -> TestResult<usize> {
            stepper.runtime_mut().pointer_move(x, y);
            stepper.step_by(HOVER_SETTLED)?;
            stepper.step_by(HOVER_SETTLED)?;
            Ok(highlighted_pixels(
                &stepper.read_rgba_buffer()?,
                rect,
                theme.highlight,
            ))
        };
        let [x, y, width, height] = rect;
        assert_eq!(marked(&mut stepper, 0.0, 0.0)?, 0, "{key} at rest");
        assert!(
            marked(&mut stepper, x + width / 2.0, y + height / 2.0)? > MIN_BORDER_PIXELS,
            "{key} under the pointer"
        );
    }
    Ok(())
}

#[test]
fn hovering_any_button_only_paints_the_colours_of_the_theme() {
    let theme = desert();
    for name in HOVER_SCENES {
        let mut runtime = opened(name, theme);
        let buttons: Vec<_> = runtime
            .elements()
            .into_iter()
            .filter(|element| element.role == "button" && !element.disabled)
            .map(|element| (element.path, element.rect))
            .collect();
        for (path, rect) in buttons {
            hover(&mut runtime, rect);
            assert_only_theme_colors(&runtime, &theme, &format!("{name}: {path}"));
        }
    }
}

#[test]
fn the_open_view_has_a_highlighted_border() {
    for theme in [aquatic(), desert()] {
        let runtime = opened(ALBUMS.name, theme);
        assert_eq!(border_color(&runtime, SELECTED_VIEW), Some(theme.highlight));
    }
}

#[test]
fn an_open_window_follows_the_theme_as_it_changes() {
    for name in [ALBUMS.name, ALBUM_SCENE, LYRICS_SCENE] {
        let mut runtime = opened(name, aquatic());
        for theme in [desert(), aquatic()] {
            runtime.set_system_contrast(Some(theme));
            settle(&mut runtime);
            assert_only_theme_colors(&runtime, &theme, name);
        }

        runtime.set_system_contrast(None);
        runtime.set_system_increased_contrast(false);
        settle(&mut runtime);
        assert_ne!(foreign_colors(&runtime, &aquatic()), Vec::<String>::new());
    }
}

#[test]
fn settings_that_have_no_effect_are_disabled_and_say_why() {
    let runtime = opened(SETTINGS.name, aquatic());
    let elements = runtime.elements();
    let with_key = |key: &str| {
        elements
            .iter()
            .find(|element| element.key.as_deref() == Some(key))
    };

    for key in ["theme-light", "material-opaque"] {
        assert_eq!(with_key(key).map(|element| element.disabled), Some(true));
    }
    assert_eq!(
        with_key("contrast-system").map(|element| element.disabled),
        Some(false)
    );
    assert!(with_key("accent-custom").is_none());
    let notes = elements
        .iter()
        .filter(|element| element.text.as_deref() == Some(NOTE));
    assert_eq!(notes.count(), 2);
}

#[test]
fn the_window_buttons_use_the_theme() {
    let theme = aquatic();
    let mut runtime = runtime_on_frame(WindowFrame::OwnControls, Env::default());
    runtime.set_system_contrast(Some(theme));
    settle(&mut runtime);

    assert_eq!(border_color(&runtime, "window-close"), Some(theme.text));
    assert_only_theme_colors(&runtime, &theme, "window buttons");
}
