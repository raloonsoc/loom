use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use loom_domain::{AlbumId, ArtistId, PlaybackEvent, PlaybackState, Theme};
use loom_subsonic::{AlbumListType, Page};
use rune::image::{encode_png_rgba8, png_rgba8};
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig, RgbaFrame};
use rune::{App, Env};

use super::sidebar::LibraryView;
use super::{SettingsSection, Shell, Startup, app_with_executor};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::manual::ManualExecutor;
use crate::fixtures::captures::{
    ALBUMS, ALBUMS_LIST, ARTIST, CONNECT, Capture, FAVORITES, FOLDERS, GPUI, LISTEN_NOW, PAIRS,
    PLAYER_BAR, PLAYLIST, PNG, PODCASTS, RADIO, RGBA_CHANNELS, RUNE, SETTINGS, SETTINGS_GENERAL,
    SETTINGS_LIBRARY, SETTINGS_PLAYBACK, SETTINGS_SERVERS, SETTINGS_SHORTCUTS, SETTLED, TREE,
    compare_pixels, connector,
};
use crate::fixtures::{FIRST_ALBUM_TITLE, MemorySettings, saved_server};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type SceneRoute = (&'static str, fn(&mut Shell));

const LOAD_ROUNDS: usize = 8;
const ALBUM_SCENE: &str = "album";
const QUEUE_SCENE: &str = "queue";
const NOW_PLAYING_SCENE: &str = "now-playing";
const LYRICS_SCENE: &str = "lyrics";
const FIRST_ALBUM: &str = "album-0";
const CAPTURE_ARTIST_ID: &str = "artist-0";
const PLAYLIST_TO_OPEN: &str = "playlist-1";
const SEARCH_SCENE: &str = "search";
const SEARCH_QUERY: &str = "track";
const TRACK_POSITION: Duration = Duration::from_secs(36);
pub(super) const SCENES: &[SceneRoute] = &[
    (CONNECT.name, connect),
    (PLAYER_BAR.name, player_bar),
    (ALBUMS.name, albums),
    (ALBUMS_LIST.name, albums),
    (LISTEN_NOW.name, listen_now),
    (ALBUM_SCENE, album),
    (QUEUE_SCENE, queue),
    (NOW_PLAYING_SCENE, now_playing),
    (LYRICS_SCENE, lyrics),
    (ARTIST.name, artist),
    (PLAYLIST.name, playlist),
    (SEARCH_SCENE, search),
    (FAVORITES.name, favorites),
    (FOLDERS.name, folders),
    (RADIO.name, radio),
    (PODCASTS.name, podcasts),
    (SETTINGS.name, settings_appearance),
    (SETTINGS_GENERAL.name, settings_general),
    (SETTINGS_LIBRARY.name, settings_library),
    (SETTINGS_PLAYBACK.name, settings_playback),
    (SETTINGS_SERVERS.name, settings_servers),
    (SETTINGS_SHORTCUTS.name, settings_shortcuts),
];

fn connect(_shell: &mut Shell) {}

fn player_bar(shell: &mut Shell) {
    let connector = connector();
    let Ok((session, album, tracks)) = fixture_playback(&connector) else {
        unreachable!("the playback capture fixture opens");
    };
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the playback capture fixture has a track");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Albums),
        UNIX_EPOCH,
    );
    shell.open_album(album);
    shell.play_tracks(tracks, 0);
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    connector.emit(PlaybackEvent::Progress {
        position: Duration::from_secs(36),
    });
}

fn queue(shell: &mut Shell) {
    playback_sheet(shell, true, false);
}

fn now_playing(shell: &mut Shell) {
    playback_sheet(shell, false, false);
}

fn lyrics(shell: &mut Shell) {
    playback_sheet(shell, true, true);
}

fn playback_sheet(shell: &mut Shell, with_upcoming: bool, open_lyrics: bool) {
    let connector = connector();
    let Ok((session, album, tracks)) = fixture_playback(&connector) else {
        unreachable!("the playback capture fixture opens");
    };
    let Some(track) = tracks.first().map(|track| track.id.clone()) else {
        unreachable!("the playback capture fixture has a track");
    };
    let upcoming = if with_upcoming {
        tracks
            .iter()
            .skip(1)
            .map(|track| track.id.clone())
            .collect()
    } else {
        Vec::new()
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Albums),
        UNIX_EPOCH,
    );
    shell.open_album(album);
    shell.play_tracks(tracks, 0);
    connector.emit(PlaybackEvent::QueueChanged {
        played: Vec::new(),
        upcoming,
    });
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    connector.emit(PlaybackEvent::Progress {
        position: TRACK_POSITION,
    });
    shell.open_sheet_at(UNIX_EPOCH);
    if open_lyrics {
        let mut tx = rune::Tx::default();
        shell.show_panel(super::player_bar::PanelTab::Lyrics, &mut tx);
    }
}

fn fixture_playback(
    connector: &crate::fixtures::FakeConnector,
) -> TestResult<(crate::Session, AlbumId, Vec<loom_domain::Track>)> {
    let session = connector.resume(saved_server()?)?;
    let album = session
        .library
        .albums(&AlbumListType::AlphabeticalByName, Page::new(1, 0)?)?
        .into_iter()
        .next()
        .ok_or_else(|| io::Error::other("fixture album missing"))?
        .id;
    let tracks = session.library.album(&album)?.tracks;
    Ok((session, album, tracks))
}

fn settle_capture(runtime: &mut rune::Runtime<Shell>, executor: &ManualExecutor) {
    for tick in 1..=4 {
        let interval = super::player_bar::EVENT_POLL_INTERVAL;
        executor.advance(interval);
        crate::shell::test_support::pump(runtime, executor);
        runtime.frame((interval * tick).as_secs_f64());
    }
}

fn settle_stepper(stepper: &mut HeadlessStepper<Shell>, executor: &ManualExecutor) -> TestResult {
    for _ in 1..=4 {
        let interval = super::player_bar::EVENT_POLL_INTERVAL;
        executor.advance(interval);
        for _ in 0..LOAD_ROUNDS {
            executor.run_pending();
            stepper.step_by(0.0).map_err(io::Error::other)?;
        }
    }
    Ok(())
}

fn open_albums(shell: &mut Shell) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector().resume(server) else {
        unreachable!("the fixture session is available");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Albums),
        UNIX_EPOCH,
    );
}

fn favorites(shell: &mut Shell) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector().resume(server) else {
        unreachable!("the fixture session is available");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Favorites),
        UNIX_EPOCH,
    );
    let mut tx = rune::Tx::default();
    shell.show_view(LibraryView::Favorites, &mut tx);
}

fn folders(shell: &mut Shell) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector().resume(server) else {
        unreachable!("the fixture session is available");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Folders),
        UNIX_EPOCH,
    );
}

fn albums(shell: &mut Shell) {
    open_albums(shell);
}

fn album(shell: &mut Shell) {
    open_albums(shell);
    let Ok(id) = AlbumId::try_from(FIRST_ALBUM) else {
        unreachable!("the fixture album id is valid");
    };
    shell.open_album(id);
}

fn artist(shell: &mut Shell) {
    open_albums(shell);
    let Ok(id) = ArtistId::try_from(CAPTURE_ARTIST_ID) else {
        unreachable!("the fixture artist is available");
    };
    shell.open_artist(id);
}

fn playlist(shell: &mut Shell) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector().resume(server) else {
        unreachable!("the fixture session is available");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Playlists),
        UNIX_EPOCH,
    );
    if let Ok(id) = loom_domain::PlaylistId::try_from(PLAYLIST_TO_OPEN) {
        let mut tx = rune::Tx::default();
        shell.open_playlist(id, &mut tx);
    }
}

fn search(shell: &mut Shell) {
    open_albums(shell);
    shell.capture_palette_search(SEARCH_QUERY);
}

fn radio(shell: &mut Shell) {
    let mut tx = rune::Tx::default();
    shell.show_view(LibraryView::Radio, &mut tx);
}

fn podcasts(shell: &mut Shell) {
    let mut tx = rune::Tx::default();
    shell.show_view(LibraryView::Podcasts, &mut tx);
}

fn listen_now(shell: &mut Shell) {
    let Ok(server) = saved_server() else {
        unreachable!("the fixture server is available");
    };
    let Ok(session) = connector().resume(server) else {
        unreachable!("the fixture session is available");
    };
    super::library::open_session(
        shell,
        session,
        super::Page::Library(super::LibraryView::Home),
        SystemTime::now(),
    );
}

fn settings_section(shell: &mut Shell, section: SettingsSection) {
    open_albums(shell);
    shell.open_settings(section, &mut rune::Tx::default());
}

fn settings_appearance(shell: &mut Shell) {
    settings_section(shell, SettingsSection::Appearance);
}

fn settings_general(shell: &mut Shell) {
    settings_section(shell, SettingsSection::General);
}

fn settings_library(shell: &mut Shell) {
    settings_section(shell, SettingsSection::Library);
}

fn settings_playback(shell: &mut Shell) {
    settings_section(shell, SettingsSection::Playback);
}

fn settings_servers(shell: &mut Shell) {
    settings_section(shell, SettingsSection::Servers);
}

fn settings_shortcuts(shell: &mut Shell) {
    settings_section(shell, SettingsSection::Shortcuts);
}

fn captures() -> impl Iterator<Item = (Capture, fn(&mut Shell))> {
    Capture::all().filter_map(|capture| {
        SCENES
            .iter()
            .find(|(name, _)| *name == capture.scene.name)
            .map(|(_, route)| (capture, *route))
    })
}

fn app(capture: Capture) -> (App<Shell>, Arc<ManualExecutor>) {
    let executor = Arc::new(ManualExecutor::new());
    let saved_server = if [
        CONNECT.name,
        ALBUMS.name,
        ALBUMS_LIST.name,
        PLAYLIST.name,
        FAVORITES.name,
        FOLDERS.name,
        PLAYER_BAR.name,
    ]
    .contains(&capture.scene.name)
    {
        None
    } else {
        let Some(server) = saved_server().ok() else {
            unreachable!("the test setup is available");
        };
        Some(server)
    };
    let startup = Startup {
        saved_server,
        settings: capture.settings(),
        output_device: None,
        updater: None,
        media: None,
    };
    let server_connector: Arc<dyn ServerConnector> = Arc::new(connector());
    let settings_store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let app = app_with_executor(
        startup,
        server_connector,
        settings_store,
        Arc::clone(&executor) as Arc<dyn crate::Executor>,
    );
    (app, executor)
}

fn tree(capture: Capture, route: fn(&mut Shell)) -> TestResult<String> {
    let (app, executor) = app(capture);
    let mut runtime = app.headless_runtime(
        (f32::from(capture.width), f32::from(capture.height)),
        Env::new(capture.appearance == Theme::Dark, f32::from(capture.scale)),
    );
    route(&mut runtime.state);
    runtime.set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    runtime.frame(0.0);
    settle_capture(&mut runtime, &executor);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    let elements = runtime.elements();
    if elements.is_empty() {
        return Err(
            io::Error::other(format!("{}: empty Rune element tree", capture.name())).into(),
        );
    }
    let formatted = format!("{elements:#?}\n");
    Ok(normalize_numbered(
        &normalize_numbered(&formatted, "page-", true),
        "table-",
        false,
    ))
}

fn normalize_numbered(tree: &str, marker: &str, scroll: bool) -> String {
    let mut normalized = String::with_capacity(tree.len());
    let mut rest = tree;
    while let Some(position) = rest.find(marker) {
        normalized.push_str(&rest[..position + marker.len()]);
        rest = &rest[position + marker.len()..];
        if scroll && let Some(scrolled) = rest.strip_prefix("scroll-") {
            normalized.push_str("scroll-");
            rest = scrolled;
        }
        let digits = rest
            .find(|character: char| !character.is_ascii_digit())
            .unwrap_or(rest.len());
        if digits > 0 {
            normalized.push('0');
            rest = &rest[digits..];
        }
    }
    normalized.push_str(rest);
    normalized
}

fn pixels(
    capture: Capture,
    route: fn(&mut Shell),
    may_skip: bool,
) -> TestResult<Option<RgbaFrame>> {
    let config = HeadlessStepperConfig::default()
        .size(f32::from(capture.width), f32::from(capture.height))
        .scale(f32::from(capture.scale))
        .dark(capture.appearance == Theme::Dark)
        .scene(capture.scene.name);
    let (app, executor) = app(capture);
    let mut stepper = match HeadlessStepper::new(app, config) {
        Ok(stepper) => stepper,
        Err(error)
            if may_skip
                && !cfg!(target_os = "macos")
                && rune::gpu::is_missing_adapter_error(&error) =>
        {
            writeln!(io::stderr().lock(), "Skipped Rune pixel check: {error}")?;
            return Ok(None);
        }
        Err(error) => return Err(io::Error::other(error).into()),
    };
    route(&mut stepper.runtime_mut().state);
    stepper.runtime_mut().set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    stepper.step_by(0.0)?;
    settle_stepper(&mut stepper, &executor)?;
    executor.advance(SETTLED);
    stepper.step_by(SETTLED.as_secs_f64())?;
    let frame = stepper.read_rgba_buffer()?;
    assert_eq!(frame.size(), capture.dimensions(), "{}", capture.name());
    Ok(Some(frame))
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::other("capture directory is missing"))?;
    fs::create_dir_all(parent)?;
    fs::write(path, bytes)
}

fn paired(capture: Capture, reference_path: &Path, rendered: &RgbaFrame) -> TestResult<Vec<u8>> {
    let contents = fs::read(reference_path).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("GPUI reference {}: {error}", reference_path.display()),
        )
    })?;
    let reference = png_rgba8(&contents)?;
    if (reference.width(), reference.height()) != rendered.size()
        || rendered.size() != capture.dimensions()
    {
        return Err(io::Error::other(format!(
            "{}: expected {:?}, GPUI reference is {}x{} and Rune is {}x{}",
            capture.name(),
            capture.dimensions(),
            reference.width(),
            reference.height(),
            rendered.width,
            rendered.height,
        ))
        .into());
    }
    let stride = usize::try_from(rendered.width)? * RGBA_CHANNELS;
    let left = reference.into_raw();
    let mut combined = Vec::with_capacity(left.len() + rendered.bytes.len());
    for (reference, rune) in left
        .chunks_exact(stride)
        .zip(rendered.bytes.chunks_exact(stride))
    {
        combined.extend_from_slice(reference);
        combined.extend_from_slice(rune);
    }
    Ok(encode_png_rgba8(
        rendered.width * 2,
        rendered.height,
        &combined,
    )?)
}

#[test]
fn capture_session_matches_the_fixture() -> TestResult {
    let server = saved_server()?;
    let session = connector().resume(server.clone())?;
    let albums = session
        .library
        .albums(&AlbumListType::AlphabeticalByName, Page::new(1, 0)?)?;
    assert_eq!(session.server, server);
    assert_eq!(
        albums.first().map(|album| album.name.as_str()),
        Some(FIRST_ALBUM_TITLE)
    );
    Ok(())
}

#[test]
fn player_bar_capture_loads_its_cover() -> TestResult {
    let Some(capture) = Capture::all().find(|capture| {
        capture.scene.name == PLAYER_BAR.name && capture.appearance == Theme::Light
    }) else {
        unreachable!("the player bar capture is registered");
    };
    let (app, executor) = app(capture);
    let mut runtime = app.headless_runtime(
        (f32::from(capture.width), f32::from(capture.height)),
        Env::default(),
    );
    runtime.set_wall_time(UNIX_EPOCH);
    player_bar(&mut runtime.state);
    executor.run_pending();
    runtime.frame(0.0);
    settle_capture(&mut runtime, &executor);
    let cover = loom_domain::CoverArtId::try_from("track-cover-album-0-track-0")?;
    let Some(browser) = runtime.state.browser() else {
        unreachable!("the capture opens the library");
    };
    assert!(
        browser.covers.image(&cover).is_some(),
        "the capture loads the bar cover"
    );
    assert!(
        browser
            .covers
            .shows_cover(super::player_bar::COVER_AREA, &cover),
        "the bar area owns the cover"
    );
    Ok(())
}

#[test]
fn rune_element_trees_are_reproducible() -> TestResult {
    for (capture, route) in captures() {
        assert_eq!(
            tree(capture, route)?,
            tree(capture, route)?,
            "{}",
            capture.name()
        );
    }
    Ok(())
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the Windows software GPU can crash the test process"
)]
fn rune_pixels_are_reproducible() -> TestResult {
    for (capture, route) in captures() {
        let Some(first) = pixels(capture, route, true)? else {
            return Ok(());
        };
        let second = pixels(capture, route, false)?
            .ok_or_else(|| io::Error::other("missing repeated frame"))?;
        compare_pixels(capture, &first.bytes, &second.bytes)?;
    }
    Ok(())
}

#[test]
#[ignore = "writes Rune captures and checks their GPUI reference pairs"]
fn write_rune_captures() -> TestResult {
    for (capture, route) in captures() {
        write(&capture.path(RUNE, TREE), tree(capture, route)?.as_bytes())?;
        let frame = pixels(capture, route, false)?
            .ok_or_else(|| io::Error::other("missing capture frame"))?;
        write(
            &capture.path(RUNE, PNG),
            &encode_png_rgba8(frame.width, frame.height, &frame.bytes)?,
        )?;
        let pair = paired(capture, &capture.path(GPUI, PNG), &frame)?;
        write(&capture.path(PAIRS, PNG), &pair)?;
    }
    Ok(())
}
