mod narrow_window;
mod rail;

use std::sync::Arc;

use loom_domain::{AccentColor, Settings, StartView, Theme, WindowMaterial};
use rune::{Color, Key, KeyEvent, KeyPlatform, Mods, Runtime};

use super::{LibraryView, SEARCH_BUTTON_ID, SETTINGS_ENTRY_ID, SIDEBAR_ID, shortcut_label};
use crate::ServerConnector;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::keymap::FOCUS_SEARCH_KEYS;
use crate::shell::test_support::{click, open_library, pump, settle};
use crate::shell::{Page, Screen, Shell, playlist_shelf};
use crate::theme::{ActiveTheme, Appearance, ContrastLevel};

fn press(runtime: &mut Runtime<Shell>, key: Key, mods: Mods) {
    runtime.key(KeyEvent { key, mods });
    runtime.frame(0.0);
}

fn shown_page(runtime: &Runtime<Shell>) -> Option<Page> {
    match &runtime.state.screen {
        Screen::Library { page, .. } => Some(*page),
        Screen::Connect(_) => None,
    }
}

fn fill(runtime: &Runtime<Shell>, key: &str) -> Option<Color> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
        .map(|element| element.fill)
}

#[test]
fn opens_listen_now_by_default() {
    let Some((runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    assert_eq!(shown_page(&runtime), Some(Page::Library(LibraryView::Home)));
}

#[test]
fn opens_on_the_start_view_from_settings() {
    for (start_view, expected) in [
        (loom_domain::StartView::Albums, LibraryView::Albums),
        (loom_domain::StartView::Artists, LibraryView::Artists),
    ] {
        let settings = Settings {
            start_view,
            ..Settings::default()
        };
        let Some((runtime, _executor, _connector)) = open_library(FakeLibrary::default(), settings)
        else {
            unreachable!("the test setup is available");
        };
        assert_eq!(shown_page(&runtime), Some(Page::Library(expected)));
    }
}

#[test]
fn clicking_an_entry_and_pressing_its_shortcut_switch_to_the_same_view() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    for (view, key, away) in [
        (LibraryView::Artists, '2', '1'),
        (LibraryView::Albums, '1', '2'),
    ] {
        press(
            &mut runtime,
            Key::Command(away),
            Mods {
                cmd: true,
                ..Mods::default()
            },
        );
        click(&mut runtime, view.entry_id());
        let clicked = shown_page(&runtime);
        press(
            &mut runtime,
            Key::Command(away),
            Mods {
                cmd: true,
                ..Mods::default()
            },
        );
        press(
            &mut runtime,
            Key::Command(key),
            Mods {
                cmd: true,
                ..Mods::default()
            },
        );
        assert_eq!(
            clicked,
            Some(Page::Library(view)),
            "clicking {}",
            view.label()
        );
        assert_eq!(shown_page(&runtime), clicked, "{key} opens the same view");
    }
}

#[test]
fn the_settings_shortcut_opens_settings() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.set_key_platform(KeyPlatform::Mac);
    press(
        &mut runtime,
        Key::Command(','),
        Mods {
            cmd: true,
            ..Mods::default()
        },
    );
    assert_eq!(
        shown_page(&runtime),
        Some(Page::Settings(crate::shell::SettingsSection::General))
    );
}

#[test]
fn the_search_button_shows_its_label_and_shortcut() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.frame(0.0);
    assert!(runtime.presented(SEARCH_BUTTON_ID).is_some());
    let texts: Vec<String> = runtime
        .elements()
        .into_iter()
        .filter_map(|element| element.text)
        .collect();
    assert!(texts.iter().any(|text| text == "Search music"));
    assert!(texts.contains(&shortcut_label(FOCUS_SEARCH_KEYS)));
    assert!(runtime.try_click(SEARCH_BUTTON_ID).is_ok());
}

#[test]
fn sidebar_and_title_bar_metrics() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    runtime.frame(0.0);
    let rect = |runtime: &Runtime<Shell>, key: &str| runtime.presented(key).map(|(rect, _)| rect);
    assert_eq!(rect(&runtime, SIDEBAR_ID), Some([8.0, 8.0, 224.0, 784.0]));
    assert_eq!(rect(&runtime, "title-bar"), Some([0.0, 0.0, 1280.0, 52.0]));
    assert_eq!(
        rect(&runtime, "page-area"),
        Some([240.0, 52.0, 1040.0, 748.0])
    );
    assert_eq!(
        rect(&runtime, "page-layer"),
        Some([0.0, 0.0, 1280.0, 800.0])
    );
    assert_eq!(
        rect(&runtime, SEARCH_BUTTON_ID),
        Some([20.0, 63.0, 200.0, 32.0])
    );
    assert_eq!(
        rect(&runtime, "sidebar-home"),
        Some([20.0, 142.0, 200.0, 30.0])
    );
    assert_eq!(
        rect(&runtime, SETTINGS_ENTRY_ID),
        Some([20.0, 750.0, 200.0, 30.0])
    );
}

#[test]
fn the_open_entry_and_the_open_playlist_are_veiled_on_the_dark_glass() {
    let settings = Settings {
        theme: Theme::Dark,
        start_view: StartView::Albums,
        ..Settings::default()
    };
    let Some((mut runtime, executor, _connector)) = open_library(FakeLibrary::default(), settings)
    else {
        unreachable!("the test setup is available");
    };
    let theme = ActiveTheme::new(
        Appearance::Dark,
        WindowMaterial::Opaque,
        AccentColor::Theme,
        ContrastLevel::Standard,
    );
    let marked = Color::from(theme.on_glass().palette.selected_background);
    let albums = LibraryView::Albums.entry_id();
    assert_eq!(fill(&runtime, albums), Some(marked));

    let playlist = playlist_shelf::entry_id(0);
    click(&mut runtime, &playlist);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(fill(&runtime, &playlist), Some(marked));
}

#[test]
fn server_specific_entries_stay_hidden_until_reported() {
    let Some((runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    for view in [
        LibraryView::Folders,
        LibraryView::Radio,
        LibraryView::Podcasts,
    ] {
        assert!(
            runtime.find(view.entry_id()).is_some(),
            "{} is offered",
            view.label()
        );
    }

    let connector = Arc::new(FakeConnector::with_library(FakeLibrary::without_radio()));
    let connection: Arc<dyn ServerConnector> = connector;
    let Some((mut runtime, executor)) =
        crate::shell::test_support::library_runtime(connection, Settings::default())
    else {
        unreachable!("the test setup is available");
    };
    crate::shell::test_support::pump(&mut runtime, &executor);
    crate::shell::test_support::settle(&mut runtime);
    assert!(runtime.find(LibraryView::Radio.entry_id()).is_none());
    assert!(runtime.find(LibraryView::Folders.entry_id()).is_some());
}
