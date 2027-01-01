mod appearance;
mod cards;
mod contrast;
mod history;
mod library;
mod navigation;
mod persistence;
mod playback;

use std::sync::Arc;

use loom_domain::AlbumId;
use loom_domain::{Server, Settings, Track};
use rune::{Env, Key, KeyEvent, KeyPlatform, Mods, Runtime, Tx};

use super::super::sidebar::SETTINGS_ENTRY_ID;
use super::super::{LibraryContent, Page, Shell, Startup, app_with_executor};
use super::SettingsSection;
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::Executor;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MemorySettings, saved_server};
use crate::shell::LibraryView;
use crate::shell::chrome::page_left;
use crate::shell::test_support::{click, pump, require_fixture, settle};

pub(super) const SETUP: &str = "the test setup is available";
pub(super) const START_ON_HOME: &str = "start-on-home";
pub(super) const START_ON_ALBUMS: &str = "start-on-albums";
pub(super) const START_ON_ARTISTS: &str = "start-on-artists";
pub(super) const SIGN_OUT_ID: &str = "sign-out";
pub(super) const SHUFFLE_KEY: &str = "player-shuffle";
pub(super) const REPEAT_KEY: &str = "player-repeat";
pub(super) const SIGN_OUT_TASK: &str = "loom-sign-out";

pub(super) type TestResult = Result<(), Box<dyn std::error::Error>>;

pub(super) struct Opened {
    pub runtime: Runtime<Shell>,
    pub executor: Arc<ManualExecutor>,
    pub connector: Arc<FakeConnector>,
    pub store: Arc<MemorySettings>,
    pub initial: Settings,
}

impl Opened {
    pub fn memory(library: FakeLibrary, settings: Settings) -> Self {
        Self::with_store(library, settings, Arc::new(MemorySettings::default()))
    }

    pub fn with_store(
        library: FakeLibrary,
        settings: Settings,
        store: Arc<MemorySettings>,
    ) -> Self {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = require_fixture(saved_server().ok());
        let executor = Arc::new(ManualExecutor::new());
        let app = app_with_executor(
            Startup {
                saved_server: Some(server),
                settings,
                output_device: None,
                updater: None,
                media: None,
            },
            Arc::clone(&connector) as Arc<dyn ServerConnector>,
            Arc::clone(&store) as Arc<dyn SettingsStore>,
            Arc::clone(&executor) as Arc<dyn Executor>,
        );
        let mut runtime = app.headless_runtime(super::super::INITIAL_SIZE, Env::default());
        runtime.set_key_platform(KeyPlatform::Mac);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        Self {
            runtime,
            executor,
            connector,
            store,
            initial: settings,
        }
    }

    pub fn reopen(&self, library: FakeLibrary) -> Self {
        let settings = self.store.saved().unwrap_or(self.initial);
        Self::with_store(library, settings, Arc::clone(&self.store))
    }

    pub fn pump(&mut self) {
        pump(&mut self.runtime, &self.executor);
        settle(&mut self.runtime);
        self.runtime.frame(0.0);
    }

    pub fn open_section(&mut self, section: SettingsSection) {
        self.runtime
            .update(|shell: &mut Shell, tx: &mut Tx| shell.open_settings(section, tx));
        settle(&mut self.runtime);
        self.runtime.frame(0.0);
    }

    pub fn click(&mut self, key: &str) {
        click(&mut self.runtime, key);
    }

    pub fn saved(&self) -> Settings {
        self.store
            .saved()
            .unwrap_or_else(|| unreachable!("{SETUP}"))
    }

    pub fn page(&self) -> Option<Page> {
        self.runtime.state.screen_page()
    }

    pub fn commands(&self) -> Vec<loom_audio::Command> {
        self.connector.player.commands()
    }
}

pub(super) fn press(runtime: &mut Runtime<Shell>, key: Key, mods: Mods) {
    runtime.key(KeyEvent { key, mods });
    runtime.frame(0.0);
}

pub(super) fn type_text(runtime: &mut Runtime<Shell>, text: &str) {
    press(runtime, Key::Text(text.to_owned()), Mods::NONE);
}

pub(super) fn drag(runtime: &mut Runtime<Shell>, key: &str, from: f32, to: f32) {
    let (down, move_to) = drag_points(runtime, key, from, to);
    runtime.pointer_down(down.0, down.1);
    runtime.frame(0.0);
    runtime.pointer_move(move_to.0, move_to.1);
    runtime.frame(0.0);
    runtime.pointer_up(move_to.0, move_to.1);
    runtime.frame(0.0);
}

pub(super) fn drag_points(
    runtime: &Runtime<Shell>,
    key: &str,
    from: f32,
    to: f32,
) -> ((f32, f32), (f32, f32)) {
    let Some(([x, y, width, height], _)) = runtime.presented(key) else {
        unreachable!("{SETUP}");
    };
    let middle = y + height * 0.5;
    ((x + width * from, middle), (x + width * to, middle))
}

pub(super) fn text_present(runtime: &Runtime<Shell>, expected: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(expected))
}

pub(super) fn fixture_server() -> Server {
    require_fixture(saved_server().ok())
}

pub(super) fn album_tracks() -> Vec<Track> {
    let Ok(album) = AlbumId::try_from("album-0") else {
        unreachable!("{SETUP}");
    };
    let Ok(tracks) = FakeLibrary::tracks(&album) else {
        unreachable!("{SETUP}");
    };
    tracks
}

pub(super) fn play_first(opened: &mut Opened) {
    let tracks = album_tracks();
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("{SETUP}");
    };
    opened
        .runtime
        .update(|shell, _| shell.play_tracks(tracks, 0));
    opened
        .connector
        .emit(loom_domain::PlaybackEvent::TrackStarted(track));
    opened
        .connector
        .emit(loom_domain::PlaybackEvent::StateChanged(
            loom_domain::PlaybackState::Playing,
        ));
    opened
        .executor
        .advance(crate::shell::player_bar::EVENT_POLL_INTERVAL);
    opened.pump();
}

#[test]
fn change_settings_persists_through_saves_queue() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.runtime.update(|shell, _| {
        shell.change_settings(|s| s.theme = loom_domain::Theme::Dark);
    });
    opened.pump();
    assert_eq!(
        opened.store.saved().map(|s| s.theme),
        Some(loom_domain::Theme::Dark)
    );
}

#[test]
fn the_shortcut_and_the_sidebar_open_settings_and_the_breadcrumb_names_the_section() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    press(&mut opened.runtime, Key::Text(",".to_owned()), Mods::CMD);
    assert_eq!(
        opened.page(),
        Some(Page::Settings(SettingsSection::General))
    );
    assert_eq!(
        opened.runtime.state.breadcrumb(),
        Some(super::super::Breadcrumb {
            root: "Settings",
            leaf: Some("General".to_owned()),
            caption: None,
        })
    );
    for section in SettingsSection::ALL {
        click(&mut opened.runtime, section.entry_id());
        assert_eq!(opened.page(), Some(Page::Settings(section)));
        assert_eq!(
            opened
                .runtime
                .state
                .breadcrumb()
                .as_ref()
                .and_then(|b| b.leaf.as_deref()),
            Some(section.label())
        );
        assert!(text_present(&opened.runtime, section.subtitle()));
    }
    click(&mut opened.runtime, LibraryView::Albums.entry_id());
    assert_eq!(opened.page(), Some(Page::Library(LibraryView::Albums)));
    click(&mut opened.runtime, SETTINGS_ENTRY_ID);
    assert_eq!(
        opened.page(),
        Some(Page::Settings(SettingsSection::General))
    );
}

#[test]
fn settings_nav_entries_expose_subtitles_icons_and_ids() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::General);
    for section in SettingsSection::ALL {
        assert!(
            opened.runtime.presented(section.entry_id()).is_some(),
            "missing nav entry {}",
            section.entry_id()
        );
    }
    assert!(text_present(&opened.runtime, "Settings"));
}

#[test]
fn the_library_opens_on_the_chosen_start_view() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::General);
    assert!(opened.runtime.presented(START_ON_HOME).is_some());
    click(&mut opened.runtime, START_ON_ARTISTS);
    opened.pump();
    assert_eq!(opened.saved().start_view, loom_domain::StartView::Artists);
    assert_eq!(
        opened.runtime.state.breadcrumb().map(|b| b.root),
        Some("Settings")
    );
    let reopened = opened.reopen(FakeLibrary::default());
    assert_eq!(reopened.page(), Some(Page::Library(LibraryView::Artists)));
    let reopened_albums = {
        let mut again = Opened::memory(FakeLibrary::default(), opened.saved());
        assert_eq!(again.page(), Some(Page::Library(LibraryView::Artists)));
        again.open_section(SettingsSection::General);
        click(&mut again.runtime, START_ON_ALBUMS);
        again.pump();
        assert_eq!(again.saved().start_view, loom_domain::StartView::Albums);
        again.reopen(FakeLibrary::default())
    };
    assert_eq!(
        reopened_albums.page(),
        Some(Page::Library(LibraryView::Albums))
    );
    let mut on_home = Opened::memory(
        FakeLibrary::default(),
        Settings {
            start_view: loom_domain::StartView::Albums,
            ..Settings::default()
        },
    );
    on_home.open_section(SettingsSection::General);
    click(&mut on_home.runtime, START_ON_HOME);
    on_home.pump();
    assert_eq!(on_home.saved().start_view, loom_domain::StartView::Home);
}

#[test]
fn signing_out_forgets_the_server_and_returns_to_connect() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Servers);
    assert!(text_present(&opened.runtime, "Server"));
    assert!(text_present(&opened.runtime, "User"));
    assert!(text_present(&opened.runtime, "Auth"));
    assert!(text_present(&opened.runtime, "Status"));
    click(&mut opened.runtime, SIGN_OUT_ID);
    opened.pump();
    assert_eq!(opened.connector.forgotten(), vec![fixture_server()]);
    assert!(matches!(
        opened.runtime.state.screen,
        crate::Screen::Connect(_)
    ));
}

#[test]
fn a_late_sign_out_reply_does_not_overwrite_another_server() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Servers);
    opened.executor.hold(SIGN_OUT_TASK);
    click(&mut opened.runtime, SIGN_OUT_ID);
    opened.executor.run_pending();
    let mut other = fixture_server();
    other.id = "other-server"
        .parse()
        .unwrap_or_else(|_| unreachable!("{SETUP}"));
    other.url = loom_domain::ServerUrl::try_from("https://other.example.test")
        .unwrap_or_else(|_| unreachable!("{SETUP}"));
    let other_id = other.id.clone();
    opened.runtime.update(|shell, _| {
        shell.screen = crate::Screen::Library {
            server: other,
            page: Page::Library(LibraryView::Albums),
            content: LibraryContent::Connecting,
        };
    });
    opened.executor.release();
    opened.pump();
    assert!(matches!(
        &opened.runtime.state.screen,
        crate::Screen::Library { server, .. } if server.id == other_id
    ));
}

#[test]
fn servers_table_shows_badges_and_status_pills() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Servers);
    assert!(text_present(&opened.runtime, "Connected"));
    assert!(text_present(&opened.runtime, "TOKEN"));
    assert!(text_present(&opened.runtime, fixture_server().url.as_str()));
    assert!(text_present(&opened.runtime, &fixture_server().username));
}

#[test]
fn shortcuts_section_lists_navigation_and_playback_shortcuts() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Shortcuts);
    assert!(text_present(&opened.runtime, "Navigation"));
    assert!(text_present(&opened.runtime, "Playback"));
    assert!(text_present(
        &opened.runtime,
        "Keyboard shortcuts available anywhere in Loom."
    ));
    assert!(text_present(&opened.runtime, "Open settings"));
    assert!(opened.runtime.presented("settings-shortcuts").is_some());
}

#[test]
fn settings_content_respects_max_width_and_available_space() {
    const HEIGHT: f32 = 800.0;
    const NAV: f32 = 200.0;
    const PADDING_X: f32 = 40.0;
    const MAX_WIDTH: f32 = 880.0;

    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    for section in [SettingsSection::General, SettingsSection::Playback] {
        opened.open_section(section);
        for width in [1000.0_f32, 1280.0_f32, 1800.0_f32] {
            opened.runtime.set_viewport((width, HEIGHT), 1.0);
            settle(&mut opened.runtime);
            let sidebar = page_left(opened.runtime.state.sidebar_mode());
            let available = width - sidebar - NAV - PADDING_X * 2.0;
            let expected = available.min(MAX_WIDTH);
            let card_rect = opened
                .runtime
                .elements()
                .into_iter()
                .find(|element| {
                    element
                        .path
                        .ends_with(&format!("scroll-{}/#0/#1", section.entry_id()))
                })
                .map(|element| element.rect);
            let Some(rect) = card_rect else {
                unreachable!("settings card missing for {section:?} at {width}");
            };
            assert!(
                (rect[2] - expected).abs() <= 1.0,
                "{section:?} at {width}px: card width {} expected {expected}",
                rect[2]
            );
        }
    }
}
