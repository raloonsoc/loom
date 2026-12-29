use loom_domain::PanelShare;
use rune::{Cursor, KeyEvent, Mods};

use super::super::divider::{DIVIDER_KEY, DIVIDER_LINE_KEY};
use super::*;
use crate::fixtures::MemorySettings;
use crate::shell::player_bar::tests::runtime_with;

const USUAL: (f32, f32) = (1280.0, 800.0);
const FAR: f32 = 5000.0;
const DRAGGED: f32 = 120.0;
const ROUNDING: f32 = 1.0;
const FADE: f64 = 0.5;

fn grab(runtime: &mut Runtime<Shell>) -> (f32, f32) {
    let [x, y, width, height] = drawn(runtime, DIVIDER_KEY);
    let point = (x + width * 0.5, y + height * 0.5);
    runtime.pointer_move(point.0, point.1);
    runtime.pointer_down(point.0, point.1);
    runtime.frame(0.0);
    point
}

fn pull(runtime: &mut Runtime<Shell>, from: (f32, f32), across: f32) {
    runtime.pointer_move(from.0 + across, from.1);
    runtime.frame(0.0);
}

fn drag_divider(runtime: &mut Runtime<Shell>, across: f32) {
    let from = grab(runtime);
    pull(runtime, from, across);
    runtime.pointer_up(from.0 + across, from.1);
    settle(runtime);
}

fn panel_width(runtime: &Runtime<Shell>) -> f32 {
    drawn(runtime, SIDE_PANEL_KEY)[2]
}

fn line_opacity(runtime: &Runtime<Shell>) -> f32 {
    let Some((_, opacity)) = runtime.presented(DIVIDER_LINE_KEY) else {
        unreachable!("the line is drawn");
    };
    opacity
}

fn assert_close(left: f32, right: f32) {
    assert!((left - right).abs() <= ROUNDING, "{left} and {right}");
}

#[test]
fn dragging_the_divider_moves_the_boundary_with_the_pointer() {
    let (mut runtime, _executor, _connector) = expanded();
    runtime.set_viewport(WIDE, 1.0);
    settle(&mut runtime);
    let before = panel_width(&runtime);

    let from = grab(&mut runtime);
    pull(&mut runtime, from, -DRAGGED);
    assert_close(panel_width(&runtime), before + DRAGGED);
    pull(&mut runtime, from, DRAGGED);
    assert_close(panel_width(&runtime), before - DRAGGED);
}

#[test]
fn the_divider_covers_the_whole_height_at_the_edge_of_the_panel() {
    let (runtime, _executor, _connector) = expanded();
    let divider = drawn(&runtime, DIVIDER_KEY);
    let line = drawn(&runtime, DIVIDER_LINE_KEY);
    let panel = drawn(&runtime, SIDE_PANEL_KEY);

    assert_eq!([divider[1], divider[3]], [panel[1], panel[3]]);
    assert_eq!([line[1], line[3]], [panel[1], panel[3]]);
    assert!(line[0] <= panel[0] && panel[0] < line[0] + line[2]);
    assert!(divider[2] > line[2] * 2.0, "{divider:?} is easy to grab");
}

#[test]
fn the_line_shows_under_the_pointer_and_while_it_is_dragged() {
    let (mut runtime, _executor, _connector) = expanded();
    settle(&mut runtime);
    assert!(line_opacity(&runtime) < f32::EPSILON);

    let from = grab(&mut runtime);
    settle(&mut runtime);
    assert!(line_opacity(&runtime) > 0.9);
    assert_eq!(runtime.cursor(), Cursor::ResizeColumn);

    pull(&mut runtime, from, -FAR);
    settle(&mut runtime);
    assert!(line_opacity(&runtime) > 0.9, "past the limit");

    runtime.pointer_up(from.0 - FAR, from.1);
    runtime.frame(FADE);
    settle(&mut runtime);
    assert!(line_opacity(&runtime) < f32::EPSILON);
}

#[test]
fn neither_side_goes_under_its_minimum() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;
    for window in [NARROW_WINDOW, USUAL, WIDE, FULL_SCREEN, ULTRAWIDE, TALL] {
        runtime.set_viewport(window, 1.0);
        runtime.update(|shell, _| shell.change_settings(|s| s.now_playing_panel = None));
        settle(&mut runtime);
        let cover = drawn(&runtime, SHEET_COVER_KEY)[2];

        drag_divider(&mut runtime, -FAR);
        let column = drawn(&runtime, PLAYING_COLUMN_KEY);
        let squeezed = drawn(&runtime, SHEET_COVER_KEY);
        assert!(squeezed[2] >= cover.min(400.0) - ROUNDING, "{window:?}");
        assert!(squeezed[0] >= column[0], "{window:?}");

        drag_divider(&mut runtime, FAR);
        assert!(panel_width(&runtime) >= 320.0, "{window:?}");
    }
    Ok(())
}

#[test]
fn a_wide_playing_column_keeps_the_volume_in_the_window() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut runtime, _executor, _connector) = expanded_with_a_queue()?;
    for window in [WIDE, FULL_SCREEN, ULTRAWIDE, TALL] {
        runtime.set_viewport(window, 1.0);
        settle(&mut runtime);
        drag_divider(&mut runtime, FAR);

        let column = drawn(&runtime, PLAYING_COLUMN_KEY);
        let cover = drawn(&runtime, SHEET_COVER_KEY);
        let chip = drawn(&runtime, OUTPUT_CHIP_KEY);
        assert!(cover[1] >= column[1], "{window:?}: {cover:?}");
        assert!(chip[1] + chip[3] <= window.1, "{window:?}: {chip:?}");
        assert!(cover[0] + cover[2] <= column[0] + column[2], "{window:?}");
    }
    Ok(())
}

#[test]
fn a_tall_window_gives_a_wider_player_a_bigger_cover() {
    let (mut runtime, _executor, _connector) = expanded();
    runtime.set_viewport(TALL, 1.0);
    settle(&mut runtime);
    let before = drawn(&runtime, SHEET_COVER_KEY)[2];

    drag_divider(&mut runtime, FAR);

    assert!(drawn(&runtime, SHEET_COVER_KEY)[2] > before);
}

#[test]
fn a_cancelled_drag_puts_the_divider_back() {
    let (mut runtime, _executor, _connector) = expanded();
    let before = panel_width(&runtime);

    let from = grab(&mut runtime);
    pull(&mut runtime, from, DRAGGED);
    assert!(panel_width(&runtime) < before);
    runtime.key(KeyEvent {
        key: rune::Key::Escape,
        mods: Mods::NONE,
    });
    settle(&mut runtime);

    assert_close(panel_width(&runtime), before);
    assert_eq!(runtime.state.settings.now_playing_panel, None);
    assert!(runtime.presented(SHEET_KEY).is_some(), "the sheet stays");
}

#[test]
fn a_click_on_the_divider_keeps_the_automatic_layout() {
    let (mut runtime, _executor, _connector) = expanded();

    let from = grab(&mut runtime);
    pull(&mut runtime, from, 1.0);
    runtime.pointer_up(from.0 + 1.0, from.1);
    settle(&mut runtime);

    assert_eq!(runtime.state.settings.now_playing_panel, None);
}

#[test]
fn a_double_click_restores_the_automatic_layout() {
    let (mut runtime, _executor, _connector) = expanded();
    let automatic = panel_width(&runtime);
    drag_divider(&mut runtime, DRAGGED);
    assert!(panel_width(&runtime) < automatic);
    runtime.frame(2.0);

    for _ in 0..2 {
        let from = grab(&mut runtime);
        runtime.pointer_up(from.0, from.1);
        runtime.frame(0.0);
    }
    settle(&mut runtime);

    assert_eq!(runtime.state.settings.now_playing_panel, None);
    assert_close(panel_width(&runtime), automatic);
}

#[test]
fn the_divider_keeps_its_share_when_the_window_changes_size() {
    let settings = Settings {
        now_playing_panel: PanelShare::try_from(0.4).ok(),
        ..Settings::default()
    };
    let (mut runtime, _executor, _connector) = expanded_with(default_tracks(), settings);

    for window in [USUAL, WIDE, FULL_SCREEN] {
        runtime.set_viewport(window, 1.0);
        settle(&mut runtime);
        let sheet = drawn(&runtime, SHEET_KEY);
        assert_close(panel_width(&runtime), sheet[2] * 0.4);
    }
}

#[test]
fn lyrics_and_queue_keep_working_beside_the_divider() {
    let (mut runtime, _executor, _connector) = expanded();
    drag_divider(&mut runtime, DRAGGED);

    click(&mut runtime, super::super::super::side_panel::LYRICS_TAB_ID);

    assert!(runtime.presented(DIVIDER_KEY).is_some());
}

#[test]
fn the_position_is_saved_on_release_for_the_next_session() {
    let connector = Arc::new(FakeConnector::default());
    let store = Arc::new(MemorySettings::default());
    let (mut runtime, executor) = runtime_with(&connector, &store, Settings::default(), None);
    start_track(&mut runtime, &connector, default_tracks());
    tick(&mut runtime, &executor);
    runtime.frame(0.0);
    click(&mut runtime, super::super::super::view::EXPAND_KEY);
    advance(&mut runtime, &executor, SHEET_SLIDE);

    let from = grab(&mut runtime);
    pull(&mut runtime, from, DRAGGED);
    pump(&mut runtime, &executor);
    assert_eq!(
        store.saved().and_then(|saved| saved.now_playing_panel),
        None,
        "nothing is written while dragging"
    );
    runtime.pointer_up(from.0 + DRAGGED, from.1);
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let dragged = panel_width(&runtime);
    let saved = store.saved();
    assert!(saved.is_some_and(|saved| saved.now_playing_panel.is_some()));

    let (restarted, _executor, _connector) =
        expanded_with(default_tracks(), saved.unwrap_or_default());
    assert_close(panel_width(&restarted), dragged);
}
