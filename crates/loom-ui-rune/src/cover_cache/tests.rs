use std::sync::atomic::{AtomicUsize, Ordering};

use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use crate::background::manual::ManualExecutor;

use super::*;

const TEST_SIZE: (f32, f32) = (10.0, 10.0);
const FRAME: f64 = 0.0;
const BEFORE_RETRY: Duration = Duration::from_secs(29);
const REQUESTED_SIZE: u32 = 400;
const TIME_STEP: Duration = Duration::from_secs(1);
const FIRST_COVER: &str = "first";
const PNG: &[u8] = include_bytes!("../../../loom-ui/tests/fixtures/cover_colors/alpha.png");
const WEBP: &[u8] = include_bytes!("../../../loom-ui/tests/fixtures/cover_colors/cover.webp");
const NON_IMAGE: &[u8] = b"<html>not an image</html>";

type Cache = CoverCache<TestState>;

struct TestState {
    cache: Option<Cache>,
}

fn select(state: &mut TestState) -> Option<&mut Cache> {
    state.cache.as_mut()
}

fn view(_: &TestState, _: &mut Cx<TestState>) -> El {
    col()
}

fn open(
    read: impl Fn(&CoverArtId) -> Result<Vec<u8>, SubsonicError> + Send + Sync + 'static,
) -> (Runtime<TestState>, Arc<ManualExecutor>, Arc<ImageCache>) {
    let images = Arc::new(ImageCache::new(Arc::new(|| {})));
    let executor = Arc::new(ManualExecutor::new());
    let app = App::new(AppSpec::without_init("covers", TEST_SIZE, view));
    let background = Background::new(app.handle(), executor.clone());
    let cache_images = Arc::clone(&images);
    let read = Arc::new(move |id: &CoverArtId, size: NonZeroU32| {
        assert_eq!(size.get(), REQUESTED_SIZE);
        read(id)
    });
    let runtime = app
        .init(move || TestState {
            cache: Some(Cache::with_source(read, cache_images, background, select)),
        })
        .headless_runtime(TEST_SIZE, Env::default());
    (runtime, executor, images)
}

fn request(runtime: &mut Runtime<TestState>, id: &CoverArtId) -> Option<Image> {
    select(&mut runtime.state).and_then(|cache| cache.cover(id))
}

fn retain(runtime: &mut Runtime<TestState>, ids: &HashSet<CoverArtId>) {
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.retain_visible(ids);
        }
    });
}

fn settle(runtime: &mut Runtime<TestState>, executor: &ManualExecutor) {
    executor.run_pending();
    runtime.frame(FRAME);
}

#[test]
fn a_failed_cover_is_retried_only_on_request_after_thirty_seconds()
-> Result<(), Box<dyn std::error::Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (mut runtime, executor, _) = open(move |_| {
        let response = if count.fetch_add(1, Ordering::SeqCst) == 0 {
            NON_IMAGE
        } else {
            PNG
        };
        Ok(response.to_vec())
    });
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    executor.advance(BEFORE_RETRY);
    runtime.frame(FRAME);
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    executor.advance(TIME_STEP);
    runtime.frame(FRAME);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(request(&mut runtime, &id).is_some());
    Ok(())
}

#[test]
fn off_screen_covers_release_decoded_images_and_can_reload_immediately()
-> Result<(), Box<dyn std::error::Error>> {
    let first = CoverArtId::try_from(FIRST_COVER)?;
    let tracked = first.clone();
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (mut runtime, executor, images) = open(move |id| {
        let bytes = if *id == tracked {
            count.fetch_add(1, Ordering::SeqCst);
            PNG
        } else {
            WEBP
        };
        Ok(bytes.to_vec())
    });
    assert!(request(&mut runtime, &first).is_none());
    settle(&mut runtime, &executor);
    let original = request(&mut runtime, &first);
    assert!(
        original
            .as_ref()
            .is_some_and(|image| image.decoded_bytes() > 0)
    );
    let original_pixels = original.as_ref().map(|image| image.pixels().id());
    drop(original);

    let recent: Vec<_> = (0..RECENT_COVERS)
        .map(|index| CoverArtId::try_from(format!("recent-{index}")))
        .collect::<Result<_, _>>()?;
    let visible = CoverArtId::try_from("visible")?;
    for id in recent.iter().chain(std::iter::once(&visible)) {
        assert!(request(&mut runtime, id).is_none());
        settle(&mut runtime, &executor);
    }
    retain(&mut runtime, &HashSet::from([visible.clone()]));

    let fresh = images.load(PNG);
    assert_ne!(
        Some(fresh.pixels().id()),
        original_pixels,
        "Rune can no longer find the decoded image"
    );
    assert!(request(&mut runtime, &visible).is_some());
    assert!(request(&mut runtime, &recent[0]).is_some());
    assert!(request(&mut runtime, &first).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(request(&mut runtime, &first).is_some());
    Ok(())
}

#[test]
fn releasing_a_cover_or_replacing_the_cache_discards_queued_results()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, images) = open(|_| Ok(PNG.to_vec()));
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    executor.run_pending();
    let queued = images.load(PNG);
    assert!(queued.decoded_bytes() > 0);
    let queued_pixels = queued.pixels().id();
    drop(queued);
    retain(&mut runtime, &HashSet::new());
    runtime.frame(FRAME);
    let fresh = images.load(PNG);
    assert_ne!(fresh.pixels().id(), queued_pixels);
    drop(fresh);

    assert!(request(&mut runtime, &id).is_none());
    executor.run_pending();
    let queued = images.load(PNG);
    let queued_pixels = queued.pixels().id();
    drop(queued);
    runtime.update(|state, _| {
        state.cache = state.cache.take().map(|cache| {
            Cache::with_source(
                cache.source.clone(),
                cache.images.clone(),
                cache.background.clone(),
                select,
            )
        });
    });
    runtime.frame(FRAME);
    assert_ne!(images.load(PNG).pixels().id(), queued_pixels);
    assert!(request(&mut runtime, &id).is_none());
    Ok(())
}

#[test]
fn cover_tint_remains_pending_until_background_extraction_finishes()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) = open(|_| Ok(PNG.to_vec()));
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let tint = |runtime: &mut Runtime<TestState>| {
        select(&mut runtime.state).map(|cache| cache.colors(&id))
    };

    assert_eq!(tint(&mut runtime), Some(CoverTint::Pending));
    settle(&mut runtime, &executor);
    executor.hold(COLORS_TASK);
    assert_eq!(tint(&mut runtime), Some(CoverTint::Pending));
    assert_eq!(tint(&mut runtime), Some(CoverTint::Pending));
    assert_eq!(executor.pending(), 1);
    executor.release();
    runtime.frame(FRAME);
    assert!(
        matches!(tint(&mut runtime), Some(CoverTint::Ready(colors)) if colors.iter().count() == MOST_COLORS)
    );
    Ok(())
}

#[test]
fn an_error_from_the_library_makes_the_cover_and_its_tint_unavailable()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) = open(|_| {
        Err(SubsonicError::Server {
            code: loom_subsonic::ErrorCode::NotFound,
            message: None,
        })
    });
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert!(request(&mut runtime, &id).is_none());
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.tint(&id)),
        Some(CoverTint::Missing)
    );
    Ok(())
}
