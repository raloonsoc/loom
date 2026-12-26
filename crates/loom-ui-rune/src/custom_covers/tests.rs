use std::io;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};

use loom_cache::CacheError;
use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use crate::background::manual::ManualExecutor;

use super::*;

const TEST_SIZE: (f32, f32) = (10.0, 10.0);
const FRAME: f64 = 0.0;
const PLAYLIST: &str = "playlist";
const OLD: &[u8] = include_bytes!("../../../loom-ui/tests/fixtures/cover_colors/grayscale.png");
const FIRST: &[u8] = include_bytes!("../../../loom-ui/tests/fixtures/cover_colors/alpha.png");
const SECOND: &[u8] = include_bytes!("../../../loom-ui/tests/fixtures/cover_colors/cover.webp");

#[derive(Default)]
struct Store {
    writes: AtomicUsize,
    removals: AtomicUsize,
}

impl PlaylistCovers for Store {
    fn load(&self, _: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError> {
        Ok(Some(OLD.to_vec()))
    }

    fn save(&self, _: &PlaylistId, _: &[u8]) -> Result<(), CacheError> {
        if self.writes.fetch_add(1, Ordering::SeqCst) == 0 {
            return Err(io::Error::other("failed to save first cover").into());
        }
        Ok(())
    }

    fn remove(&self, _: &PlaylistId) -> Result<(), CacheError> {
        self.removals.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }
}

struct State {
    covers: CustomCovers<State>,
}

fn view(_: &State, _: &mut Cx<State>) -> El {
    col()
}

fn open() -> (
    Runtime<State>,
    Arc<Store>,
    Arc<ManualExecutor>,
    Arc<ImageCache>,
) {
    let store = Arc::new(Store::default());
    let images = Arc::new(ImageCache::new(Arc::new(|| {})));
    let executor = Arc::new(ManualExecutor::new());
    let app = App::new(AppSpec::without_init("custom covers", TEST_SIZE, view));
    let background = Background::new(app.handle(), executor.clone());
    let covers = CustomCovers::new(
        store.clone(),
        images.clone(),
        background,
        |state: &mut State| Some(&mut state.covers),
    );
    let runtime = app
        .init(move || State { covers })
        .headless_runtime(TEST_SIZE, Env::default());
    (runtime, store, executor, images)
}

fn settle(runtime: &mut Runtime<State>, executor: &ManualExecutor) {
    loop {
        executor.run_pending();
        runtime.frame(FRAME);
        if executor.pending() == 0 {
            break;
        }
    }
}

#[test]
fn a_failed_save_restores_the_saved_cover_and_emits_a_rejection()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, _, executor, images) = open();
    let id = PlaylistId::try_from(PLAYLIST)?;
    assert!(runtime.state.covers.cover(&id).is_none());
    settle(&mut runtime, &executor);
    assert!(runtime.state.covers.has_custom(&id));

    executor.hold(WRITE_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    assert_eq!(
        runtime.state.covers.image(&id).map(Image::id),
        Some(images.load(FIRST).id())
    );

    executor.release();
    settle(&mut runtime, &executor);
    assert_eq!(
        runtime.state.covers.image(&id).map(Image::id),
        Some(images.load(OLD).id())
    );
    assert_eq!(
        runtime.state.covers.take_rejections().collect::<Vec<_>>(),
        [CoverRejected::NotSaved]
    );
    Ok(())
}

#[test]
fn a_failed_older_save_keeps_the_newer_cover_and_reset_removes_it()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, store, executor, images) = open();
    let id = PlaylistId::try_from(PLAYLIST)?;
    executor.hold(WRITE_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    runtime.state.covers.apply(id.clone(), SECOND.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    let newer = Some(images.load(SECOND).id());
    assert_eq!(runtime.state.covers.image(&id).map(Image::id), newer);

    executor.release();
    runtime.frame(FRAME);
    assert_eq!(store.writes.load(Ordering::SeqCst), 1);
    assert_eq!(runtime.state.covers.image(&id).map(Image::id), newer);
    settle(&mut runtime, &executor);
    assert_eq!(store.writes.load(Ordering::SeqCst), 2);
    assert_eq!(runtime.state.covers.image(&id).map(Image::id), newer);
    assert_eq!(
        runtime.state.covers.take_rejections().collect::<Vec<_>>(),
        [CoverRejected::NotSaved]
    );

    runtime.state.covers.reset(&id);
    assert!(!runtime.state.covers.has_custom(&id));
    settle(&mut runtime, &executor);
    assert!(!runtime.state.covers.has_custom(&id));
    assert_eq!(store.removals.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn invalid_oversized_and_unreadable_inputs_are_rejected_without_saving()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, store, executor, _) = open();
    let id = PlaylistId::try_from(PLAYLIST)?;
    runtime
        .state
        .covers
        .apply(id.clone(), b"not an image".to_vec());
    runtime
        .state
        .covers
        .apply(id.clone(), vec![0; MAX_COVER_BYTES + 1]);
    runtime
        .state
        .covers
        .apply(id.clone(), b"\x89PNG\r\n\x1a\n".to_vec());
    settle(&mut runtime, &executor);
    runtime.state.covers.choose_file(id, PathBuf::new());
    settle(&mut runtime, &executor);
    assert_eq!(store.writes.load(Ordering::SeqCst), 0);
    assert_eq!(
        runtime.state.covers.take_rejections().collect::<Vec<_>>(),
        [
            CoverRejected::NotAnImage,
            CoverRejected::TooLarge,
            CoverRejected::NotAnImage,
            CoverRejected::Unreadable
        ]
    );
    Ok(())
}

#[derive(Default)]
struct RecordingStore {
    writes: Mutex<Vec<Vec<u8>>>,
}

impl RecordingStore {
    fn writes(&self) -> Vec<Vec<u8>> {
        self.writes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl PlaylistCovers for RecordingStore {
    fn load(&self, _: &PlaylistId) -> Result<Option<Vec<u8>>, CacheError> {
        Ok(None)
    }

    fn save(&self, _: &PlaylistId, image: &[u8]) -> Result<(), CacheError> {
        self.writes
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(image.to_vec());
        Ok(())
    }

    fn remove(&self, _: &PlaylistId) -> Result<(), CacheError> {
        Ok(())
    }
}

fn open_with_store(
    store: Arc<dyn PlaylistCovers>,
) -> (Runtime<State>, Arc<ManualExecutor>, Arc<ImageCache>) {
    let images = Arc::new(ImageCache::new(Arc::new(|| {})));
    let executor = Arc::new(ManualExecutor::new());
    let app = App::new(AppSpec::without_init("custom covers", TEST_SIZE, view));
    let background = Background::new(app.handle(), executor.clone());
    let covers = CustomCovers::new(store, images.clone(), background, |state: &mut State| {
        Some(&mut state.covers)
    });
    let runtime = app
        .init(move || State { covers })
        .headless_runtime(TEST_SIZE, Env::default());
    (runtime, executor, images)
}

#[test]
fn a_queued_edit_writes_to_its_original_store_after_a_store_switch()
-> Result<(), Box<dyn std::error::Error>> {
    let first = Arc::new(RecordingStore::default());
    let second = Arc::new(RecordingStore::default());
    let (mut runtime, executor, _images) =
        open_with_store(Arc::clone(&first) as Arc<dyn PlaylistCovers>);
    let id = PlaylistId::try_from(PLAYLIST)?;
    executor.hold(WRITE_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    runtime.state.covers.apply(id.clone(), SECOND.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);

    runtime
        .state
        .covers
        .switch_store(Arc::clone(&second) as Arc<dyn PlaylistCovers>);
    executor.release();
    settle(&mut runtime, &executor);

    assert_eq!(first.writes(), vec![FIRST.to_vec(), SECOND.to_vec()]);
    assert_eq!(second.writes().len(), 0);
    assert_eq!(runtime.state.covers.image(&id).map(Image::id), None);
    Ok(())
}

#[test]
fn an_edit_waiting_for_a_load_writes_after_a_store_switch() -> Result<(), Box<dyn std::error::Error>>
{
    let first = Arc::new(RecordingStore::default());
    let second = Arc::new(RecordingStore::default());
    let (mut runtime, executor, _images) =
        open_with_store(Arc::clone(&first) as Arc<dyn PlaylistCovers>);
    let id = PlaylistId::try_from(PLAYLIST)?;
    executor.hold(LOAD_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    assert_eq!(first.writes().len(), 0);

    runtime
        .state
        .covers
        .switch_store(Arc::clone(&second) as Arc<dyn PlaylistCovers>);
    executor.release();
    settle(&mut runtime, &executor);

    assert_eq!(first.writes(), vec![FIRST.to_vec()]);
    assert_eq!(second.writes().len(), 0);
    Ok(())
}

#[test]
fn an_old_queued_edit_does_not_overwrite_the_new_store_cover()
-> Result<(), Box<dyn std::error::Error>> {
    let first = Arc::new(Store::default());
    let second = Arc::new(Store::default());
    let (mut runtime, executor, images) =
        open_with_store(Arc::clone(&first) as Arc<dyn PlaylistCovers>);
    let id = PlaylistId::try_from(PLAYLIST)?;
    executor.hold(WRITE_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    runtime.state.covers.apply(id.clone(), SECOND.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);

    runtime
        .state
        .covers
        .switch_store(Arc::clone(&second) as Arc<dyn PlaylistCovers>);
    executor.release();
    settle(&mut runtime, &executor);

    assert_eq!(first.writes.load(Ordering::SeqCst), 2);
    assert_eq!(second.writes.load(Ordering::SeqCst), 0);
    assert_eq!(
        runtime.state.covers.image(&id).map(Image::id),
        Some(images.load(OLD).id())
    );
    assert_eq!(
        runtime.state.covers.take_rejections().collect::<Vec<_>>(),
        []
    );
    Ok(())
}

#[test]
fn a_new_store_edit_shows_while_old_edits_drain() -> Result<(), Box<dyn std::error::Error>> {
    let first = Arc::new(RecordingStore::default());
    let second = Arc::new(RecordingStore::default());
    let (mut runtime, executor, images) =
        open_with_store(Arc::clone(&first) as Arc<dyn PlaylistCovers>);
    let id = PlaylistId::try_from(PLAYLIST)?;
    executor.hold(WRITE_TASK);
    runtime.state.covers.apply(id.clone(), FIRST.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    runtime.state.covers.apply(id.clone(), SECOND.to_vec());
    executor.run_pending();
    runtime.frame(FRAME);
    runtime
        .state
        .covers
        .switch_store(Arc::clone(&second) as Arc<dyn PlaylistCovers>);
    runtime.state.covers.apply(id.clone(), OLD.to_vec());
    executor.release();
    settle(&mut runtime, &executor);

    assert_eq!(first.writes(), vec![FIRST.to_vec(), SECOND.to_vec()]);
    assert_eq!(second.writes(), vec![OLD.to_vec()]);
    assert_eq!(
        runtime.state.covers.image(&id).map(Image::id),
        Some(images.load(OLD).id())
    );
    Ok(())
}
