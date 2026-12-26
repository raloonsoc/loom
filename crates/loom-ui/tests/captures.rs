use std::fs;
use std::io::{self, Write};
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::base::test_support::snapshots;
use gpui_kit::test::TestWindowExt;
use gpui_kit::{AnyWindowHandle, AppContext, ElementId, HeadlessAppContext, px, size};
use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState};

#[path = "../src"]
mod shared {
    pub mod fixtures;
}

pub use loom_ui::{
    AppAssets, AppShell, ConnectError, LyricsIndex, MediaSessionPort, MusicLibrary, Playback,
    PlaybackControl, PlaylistCovers, ScrobbleBacklog, ServerConnector, Session, SettingsStore,
    Startup, SystemMedia, bind_keys, register_fonts,
};
pub use shared::fixtures;

use fixtures::captures::{
    Capture, GPUI, PNG, RGBA_CHANNELS, SETTLED, Screen, TREE, compare_pixels, connector,
};
use fixtures::{FakeConnector, MemorySettings, fake_media, saved_server};

const FIRST_ALBUM: (&str, usize) = ("album-card", 0);
const FIRST_ARTIST: (&str, usize) = ("album-card-artist", 0);
const SHORT_PLAYLIST: (&str, usize) = ("sidebar-playlist", 1);
const FIRST_TRACK: (&str, usize) = ("album-track", 0);
const SEARCH_BUTTON: &str = "sidebar-search";
const SETTINGS_BUTTON: &str = "sidebar-settings";
const HOME_BUTTON: &str = "sidebar-home";
const APPEARANCE_SETTINGS: &str = "settings-appearance";
const GENERAL_SETTINGS: &str = "settings-general";
const LIBRARY_SETTINGS: &str = "settings-library";
const PLAYBACK_SETTINGS: &str = "settings-playback";
const SERVERS_SETTINGS: &str = "settings-servers";
const SHORTCUTS_SETTINGS: &str = "settings-shortcuts";
const EXPAND_ID: &str = "player-expand";
const NO_HEADLESS_ADAPTER: &str = "No usable headless GPU adapter found";
const WRITE_REFERENCES: &str = "--write-references";

const QUERY: &str = "track";
const LYRICS_TAB: &str = "sheet-tab-lyrics";
const EVENT_POLL: Duration = Duration::from_millis(16);
const TRACK_POSITION: Duration = Duration::from_secs(36);

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn click(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    id: impl Into<ElementId>,
) -> TestResult {
    let id = id.into();
    cx.update_window(window, |_, view, cx| {
        view.render_frame(cx);
        if view.try_find(id.clone()).is_none() {
            return Err(io::Error::other(format!("{id:?} is missing")));
        }
        view.click(id, cx);
        Ok(())
    })??;
    cx.run_until_parked();
    Ok(())
}

fn navigate(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    connector: &FakeConnector,
    screen: Screen,
) -> TestResult {
    match screen {
        Screen::Connect | Screen::Albums | Screen::AlbumsList => {}
        Screen::Home => click(cx, window, HOME_BUTTON)?,
        Screen::Album => click(cx, window, FIRST_ALBUM)?,
        Screen::Artist => click(cx, window, FIRST_ARTIST)?,
        Screen::Playlist => click(cx, window, SHORT_PLAYLIST)?,
        Screen::Settings => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, APPEARANCE_SETTINGS)?;
        }
        Screen::SettingsGeneral => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, GENERAL_SETTINGS)?;
        }
        Screen::SettingsLibrary => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, LIBRARY_SETTINGS)?;
        }
        Screen::SettingsPlayback => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, PLAYBACK_SETTINGS)?;
        }
        Screen::SettingsServers => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, SERVERS_SETTINGS)?;
        }
        Screen::SettingsShortcuts => {
            click(cx, window, SETTINGS_BUTTON)?;
            click(cx, window, SHORTCUTS_SETTINGS)?;
        }
        Screen::Favorites => click(cx, window, "sidebar-favorites")?,
        Screen::Folders => click(cx, window, "sidebar-folders")?,
        Screen::Radio => click(cx, window, "sidebar-radio")?,
        Screen::Podcasts => click(cx, window, "sidebar-podcasts")?,
        Screen::Search => {
            click(cx, window, SEARCH_BUTTON)?;
            cx.update_window(window, |_, window, cx| {
                window.render_frame(cx);
                window.input(QUERY, cx);
            })?;
        }
        Screen::PlayerBar | Screen::Queue | Screen::NowPlaying | Screen::Lyrics => {
            click(cx, window, FIRST_ALBUM)?;
            click(cx, window, FIRST_TRACK)?;
            let queue = connector
                .player
                .commands()
                .into_iter()
                .find_map(|command| {
                    if let Command::Play(queue) = command {
                        Some(queue)
                    } else {
                        None
                    }
                })
                .ok_or_else(|| io::Error::other("no play command for fixture track"))?;
            let current = queue
                .current()
                .ok_or_else(|| io::Error::other("fixture queue is empty"))?;
            let upcoming = if screen == Screen::NowPlaying {
                Vec::new()
            } else {
                queue.upcoming().map(|track| track.id.clone()).collect()
            };
            connector.emit(PlaybackEvent::QueueChanged {
                played: Vec::new(),
                upcoming,
            });
            connector.emit(PlaybackEvent::TrackStarted(current.id.clone()));
            connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
            connector.emit(PlaybackEvent::Progress {
                position: TRACK_POSITION,
            });
            cx.advance_clock(EVENT_POLL);
            cx.run_until_parked();
            if screen != Screen::PlayerBar {
                click(cx, window, EXPAND_ID)?;
            }
            if screen == Screen::Lyrics {
                settle(cx, window)?;
                click(cx, window, LYRICS_TAB)?;
            }
        }
    }
    Ok(())
}

fn settle(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> TestResult {
    const FRAME: Duration = Duration::from_millis(16);
    for _ in 0..(SETTLED.as_millis() / FRAME.as_millis()) {
        cx.run_until_parked();
        cx.advance_clock(FRAME);
        cx.update_window(window, |_, window, cx| window.render_frame(cx))?;
    }
    Ok(())
}

fn render<T>(
    capture: Capture,
    gpu: bool,
    read: impl FnOnce(&mut HeadlessAppContext, AnyWindowHandle) -> TestResult<T>,
) -> TestResult<T> {
    let text = gpui_kit::platform::current_platform(true).text_system();
    let mut cx = HeadlessAppContext::with_platform(text, Arc::new(AppAssets), move || {
        if gpu {
            gpui_kit::platform::current_headless_renderer()
        } else {
            Ok(None)
        }
    });
    cx.update(|cx| {
        gpui_kit::init(cx);
        register_fonts(cx)?;
        bind_keys(cx)
    })?;

    let connector = Arc::new(connector());
    let (media, _probe) = fake_media();
    let settings = Arc::new(MemorySettings::default());
    let startup = Startup {
        settings: capture.settings(),
        saved_server: (capture.scene.screen != Screen::Connect)
            .then(saved_server)
            .transpose()?,
        output_device: None,
    };
    let shared = Arc::clone(&connector);
    let window = cx.open_window(
        size(px(f32::from(capture.width)), px(f32::from(capture.height))),
        |window, cx| cx.new(|cx| AppShell::new(shared, settings, startup, media, None, window, cx)),
    )?;
    cx.simulate_window_scale_factor_change(window.into(), f32::from(capture.scale));
    cx.run_until_parked();
    navigate(&mut cx, window.into(), &connector, capture.scene.screen)?;
    settle(&mut cx, window.into())?;
    read(&mut cx, window.into())
}

fn tree(cx: &mut HeadlessAppContext, window: AnyWindowHandle) -> TestResult<String> {
    let tree = cx.update_window(window, |_, window, _| {
        let mut elements: Vec<_> = snapshots(window)
            .iter()
            .map(|node| format!("{node:?}"))
            .collect();
        elements.sort_unstable();
        elements.join("\n")
    })?;
    if tree.is_empty() {
        return Err(io::Error::other("GPUI element tree is empty").into());
    }
    Ok(tree)
}

fn reject_blank(capture: Capture, pixels: &[u8]) -> io::Result<()> {
    let (colors, _) = pixels.as_chunks::<RGBA_CHANNELS>();
    if colors.windows(2).any(|pair| pair[0] != pair[1]) {
        return Ok(());
    }
    Err(io::Error::other(format!(
        "{}: the frame is blank",
        capture.name()
    )))
}

fn screenshot(
    cx: &mut HeadlessAppContext,
    window: AnyWindowHandle,
    capture: Capture,
) -> TestResult<Vec<u8>> {
    let image = cx.capture_screenshot(window)?;
    assert_eq!(
        image.dimensions(),
        capture.dimensions(),
        "{}",
        capture.name()
    );
    let pixels = image.into_raw();
    reject_blank(capture, &pixels)?;
    Ok(pixels)
}

fn headless_renderer_available() -> TestResult<bool> {
    match gpui_kit::platform::current_headless_renderer() {
        Ok(Some(_)) => Ok(true),
        Ok(None) if !cfg!(target_os = "macos") => {
            writeln!(
                io::stderr().lock(),
                "Skipped GPUI pixel check: headless renderer unavailable"
            )?;
            Ok(false)
        }
        Err(error) if cfg!(target_os = "linux") && error.to_string() == NO_HEADLESS_ADAPTER => {
            writeln!(io::stderr().lock(), "Skipped GPUI pixel check: {error:#}")?;
            Ok(false)
        }
        other => {
            Err(io::Error::other(format!("GPUI renderer unavailable: {:?}", other.err())).into())
        }
    }
}

fn gpui_captures_are_reproducible() -> TestResult {
    let gpu = headless_renderer_available()?;
    let observe = |capture| {
        render(capture, gpu, |cx, window| {
            let pixels = if gpu {
                screenshot(cx, window, capture)?
            } else {
                Vec::new()
            };
            Ok((tree(cx, window)?, pixels))
        })
    };
    for capture in Capture::all() {
        let (first_tree, first) = observe(capture)?;
        let (second_tree, second) = observe(capture)?;
        assert_eq!(first_tree, second_tree, "{}", capture.name());
        compare_pixels(capture, &first, &second)?;
    }
    Ok(())
}

fn blank_frames_are_rejected() -> TestResult {
    let capture = Capture::all()
        .next()
        .ok_or_else(|| io::Error::other("no capture is registered"))?;
    assert!(reject_blank(capture, &[0; 8]).is_err());
    assert!(reject_blank(capture, &[]).is_err());
    assert!(reject_blank(capture, &[0, 0, 0, 255, 1, 0, 0, 255]).is_ok());
    Ok(())
}

fn write_gpui_references() -> TestResult {
    for capture in Capture::all() {
        render(capture, true, |cx, window| {
            let path = capture.path(GPUI, PNG);
            let folder = path
                .parent()
                .ok_or_else(|| io::Error::other("capture directory is missing"))?;
            fs::create_dir_all(folder)?;
            let image = cx.capture_screenshot(window)?;
            assert_eq!(
                image.dimensions(),
                capture.dimensions(),
                "{}",
                capture.name()
            );
            reject_blank(capture, image.as_raw())?;
            image.save(path)?;
            fs::write(capture.path(GPUI, TREE), tree(cx, window)?)?;
            Ok(())
        })?;
    }
    Ok(())
}

fn main() -> TestResult {
    if std::env::args()
        .skip(1)
        .any(|argument| argument == WRITE_REFERENCES)
    {
        return write_gpui_references();
    }
    blank_frames_are_rejected()?;
    gpui_captures_are_reproducible()
}
