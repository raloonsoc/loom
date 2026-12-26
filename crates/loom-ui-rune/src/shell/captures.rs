use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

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
    ALBUMS, ALBUMS_LIST, CONNECT, Capture, GPUI, LISTEN_NOW, PAIRS, PNG, RGBA_CHANNELS, RUNE,
    SETTLED, TREE, compare_pixels, connector,
};
use crate::fixtures::{FIRST_ALBUM_TITLE, MemorySettings, saved_server};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
type SceneRoute = (&'static str, fn(&mut Shell));

const LOAD_ROUNDS: usize = 8;
pub(super) const SCENES: &[SceneRoute] = &[
    (CONNECT.name, connect),
    (ALBUMS.name, albums),
    (ALBUMS_LIST.name, albums),
    (LISTEN_NOW.name, listen_now),
];

fn connect(_shell: &mut Shell) {}

fn albums(shell: &mut Shell) {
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
    let startup = Startup {
        saved_server: None,
        settings: capture.settings(),
        output_device: None,
        updater: None,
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
    super::test_support::pump(&mut runtime, &executor);
    executor.advance(SETTLED);
    runtime.frame(SETTLED.as_secs_f64());
    let mut elements = runtime.elements();
    if elements.is_empty() {
        return Err(
            io::Error::other(format!("{}: empty Rune element tree", capture.name())).into(),
        );
    }
    if let Some(page) = runtime.state.shown_page_id() {
        let page_key = format!("page-{}", page.value());
        let scroll_key = format!("page-scroll-{}", page.value());
        for element in &mut elements {
            element.path = element
                .path
                .replace(&page_key, "page-fixture")
                .replace(&scroll_key, "page-scroll-fixture");
            if let Some(key) = &mut element.key {
                if *key == page_key {
                    *key = "page-fixture".to_owned();
                } else if *key == scroll_key {
                    *key = "page-scroll-fixture".to_owned();
                }
            }
        }
    }
    Ok(format!("{elements:#?}\n"))
}

fn pixels(capture: Capture, may_skip: bool) -> TestResult<Option<RgbaFrame>> {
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
    stepper.runtime_mut().set_wall_time(UNIX_EPOCH);
    for _ in 0..LOAD_ROUNDS {
        executor.run_pending();
        stepper.step_by(0.0)?;
    }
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
    for (capture, _) in captures() {
        let Some(first) = pixels(capture, true)? else {
            return Ok(());
        };
        let second =
            pixels(capture, false)?.ok_or_else(|| io::Error::other("missing repeated frame"))?;
        compare_pixels(capture, &first.bytes, &second.bytes)?;
    }
    Ok(())
}

#[test]
#[ignore = "writes Rune captures and checks their GPUI reference pairs"]
fn write_rune_captures() -> TestResult {
    for (capture, route) in captures() {
        write(&capture.path(RUNE, TREE), tree(capture, route)?.as_bytes())?;
        let frame =
            pixels(capture, false)?.ok_or_else(|| io::Error::other("missing capture frame"))?;
        write(
            &capture.path(RUNE, PNG),
            &encode_png_rgba8(frame.width, frame.height, &frame.bytes)?,
        )?;
        let pair = paired(capture, &capture.path(GPUI, PNG), &frame)?;
        write(&capture.path(PAIRS, PNG), &pair)?;
    }
    Ok(())
}
