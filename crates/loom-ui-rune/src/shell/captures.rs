use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use loom_domain::Theme;
use loom_subsonic::{AlbumListType, Page};
use rune::image::{encode_png_rgba8, png_rgba8};
use rune::tooling::{HeadlessStepper, HeadlessStepperConfig, RgbaFrame};
use rune::{App, Env};

use super::{Shell, Startup, app_with_executor};
use crate::ServerConnector;
use crate::SettingsStore;
use crate::background::manual::ManualExecutor;
use crate::fixtures::captures::{
    CONNECT, Capture, GPUI, PAIRS, PLAYLIST, PNG, RGBA_CHANNELS, RUNE, SETTLED,
    Screen as CaptureScreen, TREE, compare_pixels, connector,
};
use crate::fixtures::{FIRST_ALBUM_TITLE, MemorySettings, saved_server};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type SceneRoute = (&'static str, fn(&mut Shell));

const PLAYLIST_TO_OPEN: &str = "playlist-1";

pub(super) const SCENES: &[SceneRoute] = &[(CONNECT.name, connect), (PLAYLIST.name, playlist)];

fn connect(_shell: &mut Shell) {}

fn playlist(shell: &mut Shell) {
    if let Ok(id) = loom_domain::PlaylistId::try_from(PLAYLIST_TO_OPEN) {
        shell.open_playlist(id);
    }
}

fn captures() -> impl Iterator<Item = (Capture, fn(&mut Shell))> {
    Capture::all().filter_map(|capture| {
        SCENES
            .iter()
            .find(|(name, _)| *name == capture.scene.name)
            .map(|(_, route)| (capture, *route))
    })
}

fn app(capture: Capture) -> TestResult<(App<Shell>, Arc<ManualExecutor>)> {
    let executor = Arc::new(ManualExecutor::new());
    let saved_server = if capture.scene.screen == CaptureScreen::Connect {
        None
    } else {
        Some(saved_server()?)
    };
    let startup = Startup {
        saved_server,
        settings: capture.settings(),
        output_device: None,
    };
    let server_connector: Arc<dyn ServerConnector> = Arc::new(connector());
    let settings_store: Arc<dyn SettingsStore> = Arc::new(MemorySettings::default());
    let app = app_with_executor(
        startup,
        server_connector,
        settings_store,
        Arc::clone(&executor) as Arc<dyn crate::Executor>,
    );
    Ok((app, executor))
}

fn tree(capture: Capture, route: fn(&mut Shell)) -> TestResult<String> {
    let (app, executor) = app(capture)?;
    let mut runtime = app.headless_runtime(
        (f32::from(capture.width), f32::from(capture.height)),
        Env::new(capture.appearance == Theme::Dark, f32::from(capture.scale)),
    );
    runtime.set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    runtime.frame(0.0);
    route(&mut runtime.state);
    executor.run_pending();
    runtime.frame(0.0);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    executor.run_pending();
    runtime.frame(SETTLED.as_secs_f64());
    let elements = runtime.elements();
    if elements.is_empty() {
        return Err(
            io::Error::other(format!("{}: empty Rune element tree", capture.name())).into(),
        );
    }
    Ok(format!("{elements:#?}\n"))
}

fn pixels(
    capture: Capture,
    route: fn(&mut Shell),
    may_skip: bool,
) -> TestResult<Option<RgbaFrame>> {
    let config = HeadlessStepperConfig::default()
        .size(f32::from(capture.width), f32::from(capture.height))
        .scale(f32::from(capture.scale))
        .dark(capture.appearance == Theme::Dark);
    let (app, executor) = app(capture)?;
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
    stepper.runtime_mut().set_wall_time(UNIX_EPOCH);
    executor.run_pending();
    stepper.step_frame()?;
    route(stepper.state_mut());
    executor.run_pending();
    stepper.step_frame()?;
    executor.advance(SETTLED);
    stepper.seek_to_time(SETTLED.as_secs_f64())?;
    executor.run_pending();
    stepper.step_frame()?;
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
