use std::time::Duration;

use loom_domain::{PlaybackState, Settings};

use super::{Opened, SettingsSection};
use crate::fixtures::FakeLibrary;
use crate::shell::library::Browser;
use crate::shell::player_bar::tests::{play_first, tick};
use crate::shell::player_bar::{SHEET_SLIDE, Sheet};
use crate::shell::test_support::{pump, settle};
use crate::shell::{Page, Shell};

fn advance(
    runtime: &mut rune::Runtime<Shell>,
    executor: &crate::background::manual::ManualExecutor,
    delta: Duration,
) {
    runtime.frame(delta.as_secs_f64());
    executor.advance(delta);
    pump(runtime, executor);
    settle(runtime);
    runtime.frame(0.0);
}

#[test]
fn opening_settings_collapses_now_playing() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    play_first(
        &mut opened.runtime,
        &opened.connector,
        PlaybackState::Playing,
    );
    tick(&mut opened.runtime, &opened.executor);
    opened
        .runtime
        .update(|shell: &mut Shell, tx| shell.expand_now_playing(tx));
    advance(&mut opened.runtime, &opened.executor, SHEET_SLIDE);
    let sheet = opened.runtime.state.browser().map(Browser::sheet);
    assert_eq!(sheet, Some(Sheet::Open));

    opened
        .runtime
        .update(|shell: &mut Shell, tx| shell.open_settings(SettingsSection::General, tx));
    opened.runtime.frame(0.0);
    assert_eq!(
        opened.runtime.state.screen_page(),
        Some(Page::Settings(SettingsSection::General))
    );
    let sheet = opened.runtime.state.browser().map(Browser::sheet);
    assert_ne!(sheet, Some(Sheet::Open));
    advance(&mut opened.runtime, &opened.executor, SHEET_SLIDE);
    let sheet = opened.runtime.state.browser().map(Browser::sheet);
    assert_eq!(sheet, Some(Sheet::Closed));
}
