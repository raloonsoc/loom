use loom_domain::ContrastPreference;
use rune::{Color, ElementInfo, Runtime};

use super::*;
use crate::shell::notice::NOTICE_KEY;
use crate::shell::test_support::{backdrop_blur, border_color, settle};

const SMALLEST_BOX: f32 = 28.0;
const SMALLEST_CORNER: f32 = 10.0;
const CARD_WIDTH: f32 = 300.0;
const CARD_HEIGHT: f32 = 100.0;
const CONNECT_CARD: &str = "connect-card";
const NOTICE: &str = "Saved";

fn open(capture: Capture, route: fn(&mut Shell), contrast: ContrastPreference) -> Runtime<Shell> {
    let (app, executor) = app(capture);
    let mut runtime = app.headless_runtime(
        (f32::from(capture.width), f32::from(capture.height)),
        Env::default(),
    );
    runtime.state.settings.contrast = contrast;
    route(&mut runtime.state);
    runtime.set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    runtime.frame(0.0);
    settle_capture(&mut runtime, &executor);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    runtime
}

fn is_painted(color: Option<Color>) -> bool {
    color.is_some_and(|color| color.a > f32::EPSILON)
}

fn has_an_old_corner(element: &ElementInfo) -> bool {
    let [_, _, width, height] = element.rect;
    let side = width.min(height);
    let painted = is_painted(Some(element.fill)) || is_painted(element.border_color);
    painted && side >= SMALLEST_BOX && element.radius > 0.0 && element.radius < SMALLEST_CORNER
}

fn is_an_outlined_card(element: &ElementInfo) -> bool {
    let [_, _, width, height] = element.rect;
    width >= CARD_WIDTH
        && height >= CARD_HEIGHT
        && element.backdrop_blur <= f32::EPSILON
        && is_painted(element.border_color)
}

fn described(runtime: &Runtime<Shell>, old: fn(&ElementInfo) -> bool) -> Vec<String> {
    runtime
        .elements()
        .iter()
        .filter(|element| !element.exiting && old(element))
        .map(|element| format!("{} {:?} {}", element.path, element.rect, element.radius))
        .collect()
}

#[test]
fn no_screen_keeps_a_line_or_a_corner_of_the_old_look() {
    let mut left = Vec::new();
    for (capture, route) in captures() {
        let runtime = open(capture, route, ContrastPreference::Standard);
        for (kind, old) in [
            ("corner", has_an_old_corner as fn(&ElementInfo) -> bool),
            ("line", is_an_outlined_card),
        ] {
            left.extend(
                described(&runtime, old)
                    .into_iter()
                    .map(|found| format!("{} {kind}: {found}", capture.name())),
            );
        }
    }
    assert!(left.is_empty(), "{}", left.join("\n"));
}

#[test]
fn cards_get_their_line_back_with_increased_contrast() {
    let Some((capture, route)) = captures().find(|(capture, _)| capture.scene.name == CONNECT.name)
    else {
        unreachable!("the connection screen is registered");
    };
    let runtime = open(capture, route, ContrastPreference::Increased);
    assert!(is_painted(border_color(&runtime, CONNECT_CARD)));
}

#[test]
fn a_notice_is_a_piece_of_glass() {
    let Some((capture, route)) = captures().find(|(capture, _)| capture.scene.name == ALBUMS.name)
    else {
        unreachable!("the albums screen is registered");
    };
    let mut runtime = open(capture, route, ContrastPreference::Standard);
    runtime.update(|shell, _| shell.show_notice(NOTICE));
    settle(&mut runtime);
    assert!(backdrop_blur(&runtime, NOTICE_KEY) > 0.0);
}
