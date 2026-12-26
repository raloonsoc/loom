use super::{TableEdit, move_edit};

#[test]
fn a_drop_lands_on_the_row_below_the_pointer() {
    assert_eq!(move_edit(1, 0, 3), Some(TableEdit::Move { from: 1, to: 0 }));
    assert_eq!(move_edit(1, 2, 3), Some(TableEdit::Move { from: 1, to: 2 }));
    assert_eq!(move_edit(1, 1, 3), None);
    assert_eq!(move_edit(1, 3, 3), None);
}

use std::cell::RefCell;
use std::sync::Arc;

use loom_domain::{AlbumId, PlaybackState, PlaylistId, Settings, Track};
use loom_subsonic::StarTarget;
use rune::{Cx, El, Env, Key, KeyEvent, Mods, Runtime, ScrollSpec, Tx, col};

use super::{RowEditing, TableHeight, TrackTable};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::test_support::{pump, require_fixture, settle};
use crate::shell::{MenuTarget, Shell, Startup, action_menu, app_with_view};

const TABLE_ID: &str = "test-tracks";
const VIEWPORT: (f32, f32) = (600.0, 400.0);

thread_local! {
    static TABLE: RefCell<Option<TrackTable>> = const { RefCell::new(None) };
    static EDITS: RefCell<Vec<TableEdit>> = const { RefCell::new(Vec::new()) };
}

const TRIGGER_KEY: &str = "test-trigger";

fn fixture_tracks() -> Vec<Track> {
    let album = require_fixture(AlbumId::try_from("album-0").ok());
    require_fixture(FakeLibrary::tracks(&album).ok())
        .into_iter()
        .take(3)
        .collect()
}

fn table_view(shell: &Shell, cx: &mut Cx<Shell>) -> El {
    let theme = shell.active_theme(cx.system_dark());
    let table = TABLE.with_borrow(|table| require_fixture(table.as_ref()).render(cx, &theme));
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
                .child(table),
        )
        .children(action_menu::render(shell, cx, &theme))
}

fn table_runtime(
    library: FakeLibrary,
    height: TableHeight,
    editing: RowEditing,
) -> (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>) {
    let mut table = TrackTable::new(TABLE_ID, height).with_editing(editing, |_, edit, _| {
        EDITS.with_borrow_mut(|edits| edits.push(edit));
    });
    table.set_tracks(fixture_tracks());
    TABLE.set(Some(table));
    EDITS.with_borrow_mut(Vec::clear);
    let connector = Arc::new(FakeConnector::with_library(library));
    let executor = Arc::new(ManualExecutor::new());
    let app = app_with_view(
        Startup {
            saved_server: Some(require_fixture(saved_server().ok())),
            settings: Settings::default(),
            output_device: None,
            updater: None,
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
    let (mut runtime, _, _) = table_runtime(FakeLibrary::default(), TableHeight::Fill, editing);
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
    let (mut runtime, executor, connector) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Content,
        RowEditing::Locked,
    );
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
    let (mut runtime, executor, _) = table_runtime(
        FakeLibrary::rejecting_favorites(),
        TableHeight::Content,
        RowEditing::Locked,
    );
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
    let (mut runtime, _, _) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Content,
        RowEditing::Locked,
    );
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
fn a_content_height_table_virtualizes_against_the_ancestor_scroll_view() {
    let (mut runtime, _, _) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Content,
        RowEditing::Locked,
    );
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

    let (mut runtime, _, connector) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Fill,
        RowEditing::Locked,
    );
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
    let (mut runtime, executor, connector) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Fill,
        RowEditing::Locked,
    );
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
    let (mut runtime, _, _) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Fill,
        RowEditing::Locked,
    );
    let track = fixture_tracks().remove(0);
    for navigate in [
        (|shell: &mut Shell| shell.show_view(crate::LibraryView::Artists)) as fn(&mut Shell),
        |shell| shell.open_settings(crate::SettingsSection::General),
    ] {
        runtime.update(|shell, tx| {
            shell.open_action_menu(MenuTarget::track(track.clone()), (10.0, 10.0), tx);
        });
        settle(&mut runtime);
        runtime.update(|shell, _| navigate(shell));
        settle(&mut runtime);
        assert!(runtime.find(action_menu::MENU_KEY).is_none());
    }
}

#[test]
fn only_a_listed_playing_track_animates_the_mark() {
    let (mut runtime, _, _) = table_runtime(
        FakeLibrary::default(),
        TableHeight::Fill,
        RowEditing::Locked,
    );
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
