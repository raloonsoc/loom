use super::{TableEdit, move_edit};

#[test]
fn a_drop_lands_on_the_row_below_the_pointer() {
    assert_eq!(move_edit(1, 0, 3), Some(TableEdit::Move { from: 1, to: 0 }));
    assert_eq!(move_edit(1, 2, 3), Some(TableEdit::Move { from: 1, to: 2 }));
    assert_eq!(move_edit(1, 1, 3), None);
    assert_eq!(move_edit(1, 3, 3), None);
}

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use loom_domain::{AlbumId, CoverArtId, PlaybackEvent, PlaybackState, PlaylistId, Settings, Track};
use loom_subsonic::StarTarget;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, ScrollSpec, Tx, col};

use super::{RowEditing, TrackTable};
use crate::CoverArea;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::player_bar::EVENT_POLL_INTERVAL;
use crate::shell::test_support::{pump, require_fixture, settle};
use crate::shell::{MenuTarget, Shell, Startup, action_menu, app_with_view};

const TABLE_ID: &str = "test-tracks";
const VIEWPORT: (f32, f32) = (600.0, 400.0);

thread_local! {
    static TABLE: RefCell<Option<TrackTable>> = const { RefCell::new(None) };
    static EDITS: RefCell<Vec<TableEdit>> = const { RefCell::new(Vec::new()) };
    static SHOWN: Cell<bool> = const { Cell::new(true) };
    static FOLLOW: Cell<bool> = const { Cell::new(false) };
    static TABLE_RENDERS: Cell<usize> = const { Cell::new(0) };
}

const MARK_FRAMES: usize = 12;
const MARK_FRAME_SECONDS: f64 = 0.05;
const TRIGGER_KEY: &str = "test-trigger";

fn fixture_tracks() -> Vec<Track> {
    let album = require_fixture(AlbumId::try_from("album-0").ok());
    require_fixture(FakeLibrary::tracks(&album).ok())
        .into_iter()
        .take(3)
        .collect()
}

fn table_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    TABLE_RENDERS.set(TABLE_RENDERS.get() + 1);
    let theme = shell.theme_for(cx);
    if FOLLOW.with(Cell::get) {
        TABLE.with_borrow_mut(|table| {
            if let Some(table) = table.as_mut() {
                table.set_now_playing(shell.now_playing());
            }
        });
    }
    let table = SHOWN
        .with(Cell::get)
        .then(|| TABLE.with_borrow(|table| require_fixture(table.as_ref()).render(cx, &theme)));
    col()
        .w_full()
        .h_full()
        .child(rune::el().key(TRIGGER_KEY).size(1.0, 1.0).focusable(true))
        .child(
            col()
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                .children(table),
        )
        .children(action_menu::render(shell, cx, &theme))
}

fn covered_tracks(prefix: &str, count: usize) -> Vec<Track> {
    let base = fixture_tracks();
    (0..count)
        .map(|index| {
            let mut track = require_fixture(base.get(index % base.len()).cloned());
            track.cover_art = Some(require_fixture(
                CoverArtId::try_from(format!("{prefix}-{index}")).ok(),
            ));
            track
        })
        .collect()
}

fn table_runtime(
    library: FakeLibrary,
    editing: RowEditing,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    table_runtime_with(library, editing, false)
}

fn covers_table_runtime(
    library: FakeLibrary,
    editing: RowEditing,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    table_runtime_with(library, editing, true)
}

fn table_runtime_with(
    library: FakeLibrary,
    editing: RowEditing,
    covers: bool,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let mut table = TrackTable::new(TABLE_ID).with_editing(editing, |_, edit, _| {
        EDITS.with_borrow_mut(|edits| edits.push(edit));
    });
    if covers {
        table = table.with_covers();
        table.set_tracks(covered_tracks("old", 3));
    } else {
        table.set_tracks(fixture_tracks());
    }
    TABLE.set(Some(table));
    SHOWN.set(true);
    FOLLOW.set(false);
    EDITS.with_borrow_mut(Vec::clear);
    let connector = Arc::new(FakeConnector::with_library(library));
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_view(
        Startup {
            saved_server: Some(require_fixture(saved_server().ok())),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn crate::ServerConnector>,
        Arc::new(MemorySettings::default()),
        Arc::clone(&executor) as Arc<dyn crate::Executor>,
        table_view,
    );
    let mut runtime = app.headless_runtime(VIEWPORT, Env::default());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn following_table_runtime(
    library: FakeLibrary,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let mut table = TrackTable::new(TABLE_ID);
    table.set_tracks(fixture_tracks());
    TABLE.set(Some(table));
    SHOWN.set(true);
    FOLLOW.set(true);
    EDITS.with_borrow_mut(Vec::clear);
    let connector = Arc::new(FakeConnector::with_library(library));
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_view(
        Startup {
            saved_server: Some(require_fixture(saved_server().ok())),
            settings: Settings::default(),
            output_device: None,
            updater: None,
            media: None,
        },
        Arc::clone(&connector) as Arc<dyn crate::ServerConnector>,
        Arc::new(MemorySettings::default()),
        Arc::clone(&executor) as Arc<dyn crate::Executor>,
        table_view,
    );
    let mut runtime = app.headless_runtime(VIEWPORT, Env::default());
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor, connector)
}

fn center(runtime: &Runtime<Shell>, slot: usize) -> (f32, f32) {
    let ([x, y, w, h], _) = require_fixture(runtime.presented(&format!("{TABLE_ID}-{slot}")));
    (x + w * 0.5, y + h * 0.5)
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn focus(runtime: &mut Runtime<Shell>) -> Option<String> {
    let focus = RefCell::new(None);
    runtime.update(|_, tx: &mut Tx| {
        *focus.borrow_mut() = tx.focused().map(str::to_owned);
    });
    focus.into_inner()
}

#[test]
fn dragging_the_middle_track_to_each_end_emits_the_exact_index() {
    let editing = RowEditing::Playlist(require_fixture(PlaylistId::try_from("playlist-0").ok()));
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), editing);
    let (_, y) = center(&runtime, 1);
    let x = 24.0;
    for (slot, expected) in [(0, 0), (2, 2)] {
        let (to_x, to_y) = center(&runtime, slot);
        runtime.pointer_move(x, y);
        runtime.pointer_down(x, y);
        runtime.pointer_move(x, y + 10.0);
        assert!(
            runtime.active_app_drag().is_some(),
            "the row started a payload drag"
        );
        runtime.pointer_move(to_x, to_y);
        runtime.frame(0.0);
        runtime.pointer_up(to_x, to_y);
        settle(&mut runtime);
        assert_eq!(
            EDITS.with_borrow_mut(Vec::pop),
            Some(TableEdit::Move {
                from: 1,
                to: expected
            })
        );
    }
}

#[test]
fn the_menu_shortcut_keeps_its_track_after_rows_refresh_and_the_pointer_moves() {
    let (mut runtime, executor, connector) =
        table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let mut tracks = fixture_tracks();
    let original = tracks[0].clone();
    let (x, y) = center(&runtime, 0);
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(&mut runtime);
    assert!(runtime.find(action_menu::MENU_KEY).is_some());
    tracks.swap(0, 1);
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(tracks));
    });
    let (x, y) = center(&runtime, 1);
    runtime.pointer_move(x, y);
    press(&mut runtime, Key::Text("l".into()));
    pump(&mut runtime, &executor);
    assert_eq!(
        connector.library.favorite_changes(),
        vec![(StarTarget::Track(original.id), !original.favorite)],
    );
}

#[test]
fn refusal_restores_the_original_favorite_and_shows_a_notice() {
    let (mut runtime, executor, _) =
        table_runtime(FakeLibrary::rejecting_favorites(), RowEditing::Locked);
    let track = fixture_tracks().remove(0);
    let before = track.favorite;
    let target = MenuTarget::track(track);
    runtime.update(|shell, tx| shell.open_action_menu(target.clone(), (110.0, 20.0), tx));
    settle(&mut runtime);
    press(&mut runtime, Key::Text("l".into()));
    assert_eq!(runtime.state.menu_favorite(&target), !before);
    pump(&mut runtime, &executor);
    assert_eq!(runtime.state.menu_favorite(&target), before);
    assert_eq!(
        runtime
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some("Could not update favorites")
    );
}

#[test]
fn escape_and_outside_click_return_focus_to_the_trigger() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let track = fixture_tracks().remove(0);
    runtime.update(|_, tx| tx.focus(TRIGGER_KEY, true));
    settle(&mut runtime);
    for outside in [false, true] {
        runtime.update(|shell, tx| {
            shell.open_action_menu(MenuTarget::track(track.clone()), (110.0, 20.0), tx);
        });
        settle(&mut runtime);
        assert_eq!(focus(&mut runtime).as_deref(), Some(action_menu::MENU_KEY));
        if outside {
            runtime.pointer_down(590.0, 390.0);
            runtime.pointer_up(590.0, 390.0);
            settle(&mut runtime);
        } else {
            press(&mut runtime, Key::Escape);
        }
        assert!(runtime.find(action_menu::MENU_KEY).is_none());
        assert_eq!(focus(&mut runtime).as_deref(), Some(TRIGGER_KEY));
    }
}

#[test]
fn a_table_virtualizes_against_the_ancestor_scroll_view() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let tracks: Vec<_> = fixture_tracks().into_iter().cycle().take(500).collect();
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(tracks));
    });
    settle(&mut runtime);
    assert!(runtime.presented(&format!("{TABLE_ID}-0")).is_some());
    assert!(runtime.presented(&format!("{TABLE_ID}-499")).is_none());
}

#[test]
fn clicking_a_row_plays_the_table_from_it() {
    use loom_audio::Command;

    let (mut runtime, _, connector) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    for index in [0, 1] {
        let (_, y) = center(&runtime, index);
        runtime.pointer_down(24.0, y);
        runtime.pointer_up(24.0, y);
        runtime.frame(0.0);
    }
    let tracks = fixture_tracks();
    let commands = connector.player.commands();
    assert_eq!(commands.len(), 2);
    assert!(matches!(&commands[0], Command::Play(queue) if queue.current() == Some(&tracks[0])));
    assert!(matches!(&commands[1], Command::Play(queue) if queue.current() == Some(&tracks[1])));
}

#[test]
fn a_second_right_click_moves_the_menu_to_that_track() {
    let (mut runtime, executor, connector) =
        table_runtime(FakeLibrary::default(), RowEditing::Locked);
    runtime.set_viewport((600.0, 900.0), 1.0);
    settle(&mut runtime);
    let tracks = fixture_tracks();
    for index in [2, 0] {
        let (x, y) = center(&runtime, index);
        runtime.secondary_down(x, y);
        runtime.secondary_up(x, y);
        settle(&mut runtime);
        assert!(runtime.find(action_menu::MENU_KEY).is_some());
    }
    press(&mut runtime, Key::Text("l".into()));
    pump(&mut runtime, &executor);
    let changed: Vec<_> = connector
        .library
        .favorite_changes()
        .into_iter()
        .map(|(target, _)| target)
        .collect();
    assert_eq!(changed, [StarTarget::Track(tracks[0].id.clone())]);
}

#[test]
fn changing_the_view_closes_the_menu() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let track = fixture_tracks().remove(0);
    for navigate in [
        (|shell: &mut Shell, tx: &mut Tx| shell.show_view(crate::LibraryView::Artists, tx))
            as fn(&mut Shell, &mut Tx),
        |shell, tx| shell.open_settings(crate::SettingsSection::General, tx),
    ] {
        runtime.update(|shell, tx| {
            shell.open_action_menu(MenuTarget::track(track.clone()), (10.0, 10.0), tx);
        });
        settle(&mut runtime);
        runtime.update(navigate);
        settle(&mut runtime);
        assert!(runtime.find(action_menu::MENU_KEY).is_none());
    }
}

#[test]
fn a_table_follows_the_player_when_created_and_on_every_change() {
    let (mut runtime, executor, connector) = following_table_runtime(FakeLibrary::default());
    runtime.window_focus(true);
    assert!(
        runtime.find("playing-mark").is_none(),
        "nothing is playing when the table is created"
    );
    let tracks = fixture_tracks();
    let Some(first) = tracks.first().cloned() else {
        unreachable!("the fixture album has a track");
    };
    runtime.update(|shell, _| shell.play_tracks(tracks.clone(), 0));
    connector.emit(PlaybackEvent::TrackStarted(first.id.clone()));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(
        runtime.state.now_playing(),
        Some((first.id.clone(), PlaybackState::Playing))
    );
    assert!(
        runtime.find("playing-mark").is_some(),
        "the table shows the playing track while playing"
    );
    assert!(
        runtime.next_wake().is_some(),
        "the mark animates while playing"
    );

    runtime.update(|_, _| {
        let mut replacement = TrackTable::new(TABLE_ID);
        replacement.set_tracks(tracks.clone());
        TABLE.set(Some(replacement));
    });
    settle(&mut runtime);
    assert!(
        runtime.find("playing-mark").is_some(),
        "a table created while a track plays shows the mark"
    );

    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    executor.advance(EVENT_POLL_INTERVAL);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(
        runtime.find("playing-mark").is_some(),
        "the table still marks the paused track"
    );
    assert!(runtime.next_wake().is_none(), "the mark rests while paused");
}

#[test]
fn the_playing_mark_moves_without_building_the_page_again() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    runtime.window_focus(true);
    let tracks = fixture_tracks();
    let playing = Some((tracks[0].id.clone(), PlaybackState::Playing));
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| {
            let table = require_fixture(table.as_mut());
            table.set_tracks(tracks.clone());
            table.set_now_playing(playing);
        });
    });
    settle(&mut runtime);
    assert!(
        runtime
            .loop_step_checked_headless(MARK_FRAME_SECONDS)
            .is_ok()
    );
    TABLE_RENDERS.set(0);
    let repainted_alone = (0..MARK_FRAMES)
        .map(|_| runtime.loop_step_checked_headless(MARK_FRAME_SECONDS))
        .collect::<Vec<_>>();
    assert_eq!(repainted_alone, vec![Ok((0, 0.0)); MARK_FRAMES]);
    assert_eq!(TABLE_RENDERS.get(), 0);
}

#[test]
fn only_a_listed_playing_track_animates_the_mark() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    runtime.window_focus(true);
    let tracks = fixture_tracks();
    let playing = Some((tracks[0].id.clone(), PlaybackState::Playing));
    for (listed, now_playing, animated) in [
        (&tracks[1..], playing.clone(), false),
        (&tracks[..], playing, true),
        (
            &tracks[..],
            Some((tracks[0].id.clone(), PlaybackState::Paused)),
            false,
        ),
    ] {
        runtime.update(|_, _| {
            TABLE.with_borrow_mut(|table| {
                let table = require_fixture(table.as_mut());
                table.set_now_playing(now_playing);
                table.set_tracks(listed.to_vec());
            });
        });
        settle(&mut runtime);
        assert_eq!(runtime.next_wake().is_some(), animated);
    }
}

#[test]
fn the_playing_mark_stops_waking_the_view_when_its_row_scrolls_offscreen() {
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), RowEditing::Locked);
    runtime.window_focus(true);
    let mut tracks = fixture_tracks();
    let playing = tracks[0].id.clone();
    tracks.extend(std::iter::repeat_n(tracks[1].clone(), 32));
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| {
            let table = require_fixture(table.as_mut());
            table.set_tracks(tracks);
            table.set_now_playing(Some((playing, PlaybackState::Playing)));
        });
    });
    settle(&mut runtime);
    assert!(runtime.next_wake().is_some());

    runtime.update(|_, tx| tx.scroll_to_instant(TABLE_ID, 0.0, 900.0));
    settle(&mut runtime);
    assert!(
        runtime
            .scroll_offset_f64(TABLE_ID)
            .is_some_and(|(_, y)| y > 800.0),
        "the playing row scrolled out of view"
    );
    runtime.frame(1.0);
    assert!(runtime.next_wake().is_none());

    runtime.update(|_, tx| tx.scroll_to_instant(TABLE_ID, 0.0, 0.0));
    settle(&mut runtime);
    assert!(runtime.next_wake().is_some());
}

fn row_element(runtime: &Runtime<Shell>, slot: usize) -> Option<rune::ElementInfo> {
    let key = format!("{TABLE_ID}-{slot}");
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key.as_str()))
}

fn presented_rows(runtime: &Runtime<Shell>, count: usize) -> Vec<(usize, [f32; 4])> {
    (0..count)
        .filter_map(|index| {
            let key = format!("{TABLE_ID}-{index}");
            runtime.presented(&key).map(|(rect, _)| (index, rect))
        })
        .collect()
}

#[test]
fn replacing_tracks_requests_the_new_visible_covers_with_the_same_range()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, connector) =
        covers_table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let initial = connector.library.cover_fetches();
    for index in 0..3 {
        assert!(initial.contains_key(&CoverArtId::try_from(format!("old-{index}"))?));
    }
    let next = covered_tracks("new", 3);
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(next));
    });
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let fetches = connector.library.cover_fetches();
    let Some(area) = TABLE.with_borrow(|table| {
        table
            .as_ref()
            .map(|table| CoverArea::owned(TABLE_ID, table.instance))
    }) else {
        unreachable!("the table is available");
    };
    for index in 0..3 {
        let old = CoverArtId::try_from(format!("old-{index}"))?;
        let new = CoverArtId::try_from(format!("new-{index}"))?;
        assert!(
            fetches.contains_key(&new),
            "the new visible cover {index} is requested"
        );
        assert!(
            runtime
                .state
                .browser()
                .is_some_and(|browser| browser.covers.shows_cover(area, &new)),
            "the new visible cover {index} joins the table area"
        );
        assert!(
            !runtime
                .state
                .browser()
                .is_some_and(|browser| browser.covers.shows_cover(area, &old)),
            "the old visible cover {index} leaves the table area"
        );
    }
    Ok(())
}

#[test]
fn replacing_tracks_keeps_the_scroll_position() {
    let (mut runtime, executor, _) =
        covers_table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let many = covered_tracks("old", 30);
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(many));
    });
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    runtime.update(|_, tx| tx.scroll_to_instant(TABLE_ID, 0.0, 300.0));
    settle(&mut runtime);
    let before = presented_rows(&runtime, 30);
    assert!(
        before
            .iter()
            .find(|(index, _)| *index == 0)
            .is_some_and(|(_, rect)| rect[1] < -100.0),
        "the table scrolled down before the replacement"
    );
    let next = covered_tracks("new", 30);
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(next));
    });
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    let after = presented_rows(&runtime, 30);
    for (index, rect) in &after {
        let Some((_, before_rect)) = before.iter().find(|(seen, _)| seen == index) else {
            unreachable!("row {index} stays visible after the replacement");
        };
        assert!(
            (rect[1] - before_rect[1]).abs() <= 0.5,
            "row {index} keeps its scroll position"
        );
    }
    assert!(
        after
            .iter()
            .find(|(index, _)| *index == 0)
            .is_some_and(|(_, rect)| rect[1] < -100.0),
        "the replacement did not scroll back to the top"
    );
}

#[test]
fn replacing_tracks_keeps_the_hover_of_an_unchanged_row() {
    let (mut runtime, _executor, _) =
        covers_table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let (x, y) = center(&runtime, 1);
    runtime.pointer_move(x, y);
    runtime.frame(0.0);
    settle(&mut runtime);
    let Some(before) = row_element(&runtime, 1) else {
        unreachable!("the hovered row is presented");
    };
    assert!(before.hover > 0.5);
    let mut next = covered_tracks("old", 3);
    let changed = require_fixture(CoverArtId::try_from("changed-0").ok());
    if let Some(track) = next.first_mut() {
        track.cover_art = Some(changed);
    }
    runtime.update(|_, _| {
        TABLE.with_borrow_mut(|table| require_fixture(table.as_mut()).set_tracks(next));
    });
    settle(&mut runtime);
    let Some(after) = row_element(&runtime, 1) else {
        unreachable!("the untouched row stays presented");
    };
    assert_eq!(
        after.path, before.path,
        "the untouched row keeps its element"
    );
    assert!(after.hover > 0.5, "the untouched row keeps its hover");
}

#[test]
fn unmounting_the_table_hides_its_cover_area() {
    let (mut runtime, _executor, _) =
        covers_table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let area = TABLE.with_borrow(|table| {
        table
            .as_ref()
            .map(|table| CoverArea::owned(TABLE_ID, table.instance))
    });
    let Some(area) = area else {
        unreachable!("the table is available");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "the table shows its cover area"
    );
    SHOWN.set(false);
    runtime.update(|_, _| {});
    settle(&mut runtime);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(area)),
        "the table hides its cover area when it unmounts"
    );
}

#[test]
fn replacing_the_table_with_a_new_instance_forgets_the_old_cover_area()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) =
        covers_table_runtime(FakeLibrary::default(), RowEditing::Locked);
    let Some(old_area) = TABLE.with_borrow(|table| {
        table
            .as_ref()
            .map(|table| CoverArea::owned(TABLE_ID, table.instance))
    }) else {
        unreachable!("the table is available");
    };
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(old_area)),
        "the old table shows its cover area"
    );
    let mut replacement = TrackTable::new(TABLE_ID).with_covers();
    replacement.set_tracks(covered_tracks("new", 3));
    let new_instance = replacement.instance;
    TABLE.set(Some(replacement));
    runtime.update(|_, _| {});
    settle(&mut runtime);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let new_area = CoverArea::owned(TABLE_ID, new_instance);
    assert!(
        !runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(old_area)),
        "the replaced table forgets its cover area"
    );
    assert!(
        runtime
            .state
            .browser()
            .is_some_and(|browser| browser.covers.shows(new_area)),
        "the new table shows its cover area"
    );
    for index in 0..3 {
        let id = CoverArtId::try_from(format!("new-{index}"))?;
        let browser = runtime.state.browser().ok_or("the browser is open")?;
        assert!(
            browser.covers.shows_cover(new_area, &id),
            "the new visible cover {index} belongs to the new table"
        );
        assert!(
            browser.covers.image(&id).is_some(),
            "the new visible cover {index} is not hidden"
        );
    }
    Ok(())
}
