use loom_domain::SidebarMode;
use rune::{ElementInfo, Runtime};

use super::*;

const SMALL_WINDOW: (f32, f32) = (940.0, 700.0);
const SIDEBARS: [SidebarMode; 2] = [SidebarMode::Expanded, SidebarMode::Compact];
const PLAYER_BAR_KEY: &str = "player-bar";
const FIRST_SONG: &str = "album-track-0";
const PLAYING_COLUMN: &str = "now-playing-column";
const PLAYING_PARTS: [&str; 5] = [
    "now-playing-cover",
    "player-progress",
    "player-toggle",
    "player-volume",
    "now-playing-output",
];
const PLAYING_MARGIN: f32 = 16.0;
const SHORTEST_PROGRESS: f32 = 100.0;
const ROUNDING: f32 = 1.0;

fn open(capture: Capture, route: fn(&mut Shell), sidebar: SidebarMode) -> Runtime<Shell> {
    let (app, executor) = app(capture);
    let mut runtime = app.headless_runtime(SMALL_WINDOW, Env::default());
    runtime.state.narrow_window.sidebar = sidebar;
    route(&mut runtime.state);
    runtime.set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    runtime.frame(0.0);
    settle_capture(&mut runtime, &executor);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    runtime
}

fn is_shown(element: &ElementInfo) -> bool {
    let [_, _, width, height] = element.visible;
    !element.exiting && element.opacity > 0.0 && width > ROUNDING && height > ROUNDING
}

fn is_cut_across(element: &ElementInfo) -> bool {
    let [_, _, width, _] = element.rect;
    let is_text = element.text.is_some();
    let is_control = element.role == "button" || element.focusable;
    (is_text || is_control) && element.visible[2] + ROUNDING < width
}

fn is_squeezed(element: &ElementInfo) -> bool {
    element
        .text_size
        .is_some_and(|[width, _]| width > element.rect[2] + ROUNDING)
        || element.text_cut
}

fn found(runtime: &Runtime<Shell>, wrong: fn(&ElementInfo) -> bool) -> Vec<String> {
    runtime
        .elements()
        .iter()
        .filter(|element| is_shown(element) && wrong(element))
        .map(|element| {
            format!(
                "{} {:?} shows {:?} {:?}",
                element.path, element.rect, element.visible, element.text
            )
        })
        .collect()
}

#[test]
fn nothing_is_cut_in_a_small_window() {
    let mut cut = Vec::new();
    for (capture, route) in captures().filter(|(capture, _)| capture.appearance == Theme::Dark) {
        for sidebar in SIDEBARS {
            let runtime = open(capture, route, sidebar);
            for wrong in [is_cut_across as fn(&ElementInfo) -> bool, is_squeezed] {
                cut.extend(
                    found(&runtime, wrong)
                        .into_iter()
                        .map(|found| format!("{} {sidebar:?}: {found}", capture.name())),
                );
            }
        }
    }
    assert!(cut.is_empty(), "{}", cut.join("\n"));
}

fn dark(scene: &str) -> (Capture, fn(&mut Shell)) {
    let Some(found) = captures()
        .find(|(capture, _)| capture.scene.name == scene && capture.appearance == Theme::Dark)
    else {
        unreachable!("{scene} is registered");
    };
    found
}

fn rect_inside(runtime: &Runtime<Shell>, outer: &str, key: &str) -> Option<[f32; 4]> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key) && element.path.contains(outer))
        .map(|element| element.rect)
}

#[test]
fn an_album_shows_a_song_above_the_player_in_a_small_window() {
    let (capture, route) = dark(PLAYER_BAR.name);
    for sidebar in SIDEBARS {
        let runtime = open(capture, route, sidebar);
        let [Some(song), Some(player)] =
            [FIRST_SONG, PLAYER_BAR_KEY].map(|key| runtime.presented(key).map(|(rect, _)| rect))
        else {
            unreachable!("the album plays");
        };
        assert!(song[1] + song[3] <= player[1], "{song:?} over {player:?}");
        let progress = rect_inside(&runtime, PLAYER_BAR_KEY, "player-progress");
        assert!(
            progress.is_some_and(|[_, _, width, _]| width >= SHORTEST_PROGRESS),
            "{progress:?}"
        );
    }
}

#[test]
fn now_playing_fits_whole_in_a_small_window() {
    let (capture, route) = dark(LYRICS_SCENE);
    for sidebar in SIDEBARS {
        let runtime = open(capture, route, sidebar);
        let Some(([left, _, width, _], _)) = runtime.presented(PLAYING_COLUMN) else {
            unreachable!("now playing is open");
        };
        for part in PLAYING_PARTS {
            let Some([x, y, wide, tall]) = rect_inside(&runtime, PLAYING_COLUMN, part) else {
                unreachable!("{part} is shown");
            };
            assert!(y + tall <= SMALL_WINDOW.1, "{part} ends at {}", y + tall);
            assert!(x >= left + PLAYING_MARGIN, "{part} starts at {x}");
            assert!(x + wide <= left + width - PLAYING_MARGIN, "{part}");
        }
    }
}
