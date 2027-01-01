use std::num::NonZeroU32;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;

use loom_subsonic::SubsonicError;
use rune::{App, AppSpec, Cx, El, Env, Runtime, col};

use crate::background::manual::ManualExecutor;

use super::*;

mod kept;
mod large;

const TEST_SIZE: (f32, f32) = (10.0, 10.0);
const FRAME: f64 = 0.0;
const BEFORE_RETRY: Duration = Duration::from_secs(29);
const REQUESTED_SIZE: u32 = 400;
const TIME_STEP: Duration = Duration::from_secs(1);
const FIRST_COVER: &str = "first";
const PNG: &[u8] = include_bytes!("../../tests/fixtures/cover_colors/alpha.png");
const WEBP: &[u8] = include_bytes!("../../tests/fixtures/cover_colors/cover.webp");
const JPEG: &[u8] = include_bytes!("../../tests/fixtures/cover_colors/cover.jpg");
const NON_IMAGE: &[u8] = b"\x89PNG\r\n\x1a\n";
const WORKER_DEADLINE: Duration = Duration::from_secs(3);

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
    open_sized(move |id, size| {
        assert_eq!(size.get(), REQUESTED_SIZE);
        read(id)
    })
}

fn open_sized(
    read: impl Fn(&CoverArtId, NonZeroU32) -> Result<Vec<u8>, SubsonicError> + Send + Sync + 'static,
) -> (Runtime<TestState>, Arc<ManualExecutor>, Arc<ImageCache>) {
    open_kept(read, None)
}

fn open_kept(
    read: impl Fn(&CoverArtId, NonZeroU32) -> Result<Vec<u8>, SubsonicError> + Send + Sync + 'static,
    kept: Option<KeptCovers>,
) -> (Runtime<TestState>, Arc<ManualExecutor>, Arc<ImageCache>) {
    let images = Arc::new(ImageCache::new(Arc::new(|| {})));
    let executor = Arc::new(ManualExecutor::new());
    let app = App::new(AppSpec::without_init("covers", TEST_SIZE, view));
    let background = Background::new(app.handle(), executor.clone());
    let cache_images = Arc::clone(&images);
    let runtime = app
        .init(move || TestState {
            cache: Some(Cache::with_source(
                Arc::new(read),
                kept,
                cache_images,
                background,
                select,
            )),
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
            cache.retain_visible(&ids.iter().cloned().map(SizedCover::standard).collect());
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
    assert!(
        select(&mut runtime.state)
            .is_some_and(|cache| !cache.source.is_here(&SizedCover::standard(id.clone())))
    );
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
fn off_screen_covers_release_decoded_images_and_reload_without_a_second_request()
-> Result<(), Box<dyn std::error::Error>> {
    let first = CoverArtId::try_from(FIRST_COVER)?;
    let recent = CoverArtId::try_from("recent")?;
    let visible = CoverArtId::try_from("visible")?;
    let (tracked, shown) = (first.clone(), visible.clone());
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (mut runtime, executor, images) = open(move |id| {
        let bytes = if *id == tracked {
            count.fetch_add(1, Ordering::SeqCst);
            PNG
        } else if *id == shown {
            JPEG
        } else {
            WEBP
        };
        Ok(bytes.to_vec())
    });
    for id in [&recent, &first, &visible] {
        assert!(request(&mut runtime, id).is_none());
        settle(&mut runtime, &executor);
    }

    let original = request(&mut runtime, &first);
    assert!(
        original
            .as_ref()
            .is_some_and(|image| image.decoded_bytes() > 0)
    );
    let original_pixels = original.as_ref().map(|image| image.pixels().id());
    drop(original);
    let budget = request(&mut runtime, &recent).map_or(0, |image| image.decoded_bytes());
    assert!(budget > 0);
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = budget;
    }
    retain(&mut runtime, &HashSet::from([visible.clone()]));

    let fresh = images.load(PNG);
    assert_ne!(
        Some(fresh.pixels().id()),
        original_pixels,
        "Rune can no longer find the decoded image"
    );
    drop(fresh);
    assert!(request(&mut runtime, &visible).is_some());
    assert!(request(&mut runtime, &recent).is_some());
    assert!(request(&mut runtime, &first).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(request(&mut runtime, &first).is_some());
    Ok(())
}

#[test]
fn visible_covers_remain_even_with_no_decoded_budget() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, images) = open(|id| {
        Ok(if id.as_ref() == FIRST_COVER {
            PNG
        } else {
            WEBP
        }
        .to_vec())
    });
    let visible = CoverArtId::try_from(FIRST_COVER)?;
    let hidden = CoverArtId::try_from("hidden")?;
    for id in [&visible, &hidden] {
        assert!(request(&mut runtime, id).is_none());
        settle(&mut runtime, &executor);
    }
    let hidden_pixels = request(&mut runtime, &hidden).map(|image| image.pixels().id());
    assert!(hidden_pixels.is_some());
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = 0;
    }
    retain(&mut runtime, &HashSet::from([visible.clone()]));
    assert_ne!(Some(images.load(WEBP).pixels().id()), hidden_pixels);
    assert!(request(&mut runtime, &visible).is_some_and(|image| image.decoded_bytes() > 0));
    Ok(())
}

#[test]
fn a_download_that_finishes_off_screen_is_reused_when_the_cover_returns()
-> Result<(), Box<dyn std::error::Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (started_tx, started_rx) = mpsc::channel();
    let (finish_tx, finish_rx) = mpsc::channel();
    let finish_rx = Mutex::new(finish_rx);
    let (mut runtime, executor, _) = open(move |_| {
        if count.fetch_add(1, Ordering::SeqCst) == 0 {
            assert!(started_tx.send(()).is_ok());
            let _signal = finish_rx
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(WORKER_DEADLINE);
        }
        Ok(PNG.to_vec())
    });
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    thread::scope(|scope| -> Result<(), Box<dyn std::error::Error>> {
        let finish_tx = finish_tx;
        scope.spawn(|| executor.run_pending());
        started_rx.recv_timeout(WORKER_DEADLINE)?;
        retain(&mut runtime, &HashSet::new());
        finish_tx.send(())?;
        Ok(())
    })?;
    assert!(
        request(&mut runtime, &id).is_none(),
        "the cover returns before its download is applied"
    );
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(request(&mut runtime, &id).is_some());
    Ok(())
}

#[test]
fn replacing_the_cache_discards_queued_results() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, images) = open(|_| Ok(PNG.to_vec()));
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    executor.run_pending();
    let queued = images.load(PNG);
    let queued_pixels = queued.pixels().id();
    drop(queued);
    runtime.update(|state, _| {
        state.cache = state.cache.take().map(|cache| {
            Cache::with_source(
                Arc::new(|_, _| Ok(PNG.to_vec())),
                None,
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
fn a_download_that_fails_off_screen_still_waits_for_the_retry_delay()
-> Result<(), Box<dyn std::error::Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (mut runtime, executor, _) = open(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(NON_IMAGE.to_vec())
    });
    let id = CoverArtId::try_from(FIRST_COVER)?;
    assert!(request(&mut runtime, &id).is_none());
    executor.run_pending();
    retain(&mut runtime, &HashSet::new());
    runtime.frame(FRAME);
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    executor.advance(COVER_RETRY_DELAY);
    runtime.frame(FRAME);
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    Ok(())
}

#[test]
fn a_fast_scroll_downloads_a_few_covers_at_once_and_skips_the_ones_that_left()
-> Result<(), Box<dyn std::error::Error>> {
    let calls = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&calls);
    let (mut runtime, executor, _) = open(move |_| {
        count.fetch_add(1, Ordering::SeqCst);
        Ok(PNG.to_vec())
    });
    let ids = (0..MAX_DOWNLOADS * 3)
        .map(|index| CoverArtId::try_from(format!("cover-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    for id in &ids {
        assert!(request(&mut runtime, id).is_none());
    }
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.downloads),
        Some(MAX_DOWNLOADS)
    );

    let last = ids.last().cloned().ok_or("no cover was requested")?;
    retain(&mut runtime, &HashSet::from([last.clone()]));
    settle(&mut runtime, &executor);
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), MAX_DOWNLOADS + 1);
    assert!(request(&mut runtime, &last).is_some());
    Ok(())
}

#[test]
fn stalled_downloads_expire_and_let_the_other_covers_load() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut runtime, executor, _) = open(|_| Ok(PNG.to_vec()));
    let downloaded = CoverArtId::try_from("downloaded")?;
    assert!(request(&mut runtime, &downloaded).is_none());
    settle(&mut runtime, &executor);
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = 0;
    }
    retain(&mut runtime, &HashSet::new());

    executor.hold(FETCH_TASK);
    let ids = (0..=MAX_DOWNLOADS)
        .map(|index| CoverArtId::try_from(format!("cover-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    for id in &ids {
        assert!(request(&mut runtime, id).is_none());
    }
    assert!(request(&mut runtime, &downloaded).is_none());
    let decoding = |cache: &mut Cache| {
        matches!(
            cache.covers.of(CoverSize::Standard).get(&downloaded),
            Some(Cover::Loading {
                stage: Stage::Decoding { .. },
                ..
            })
        )
    };
    assert!(select(&mut runtime.state).is_some_and(decoding));

    let last = ids.last().ok_or("no cover was requested")?;
    let waiting = |cache: &mut Cache| {
        matches!(
            cache.covers.of(CoverSize::Standard).get(last),
            Some(Cover::Loading {
                stage: Stage::Waiting,
                ..
            })
        )
    };
    assert!(select(&mut runtime.state).is_some_and(waiting));
    executor.advance(DOWNLOAD_TIMEOUT);
    runtime.frame(FRAME);
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.downloads),
        Some(1),
        "the stalled downloads give their places back"
    );
    executor.release();
    runtime.frame(FRAME);
    assert!(request(&mut runtime, last).is_some());
    assert!(request(&mut runtime, &ids[0]).is_none());
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.downloads),
        Some(0)
    );
    Ok(())
}

#[test]
fn an_oversized_cover_does_not_evict_the_smaller_ones() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) = open(|id| {
        Ok(if id.as_ref() == FIRST_COVER {
            PNG
        } else {
            WEBP
        }
        .to_vec())
    });
    let mut covers = Vec::new();
    for name in [FIRST_COVER, "second"] {
        let id = CoverArtId::try_from(name)?;
        assert!(request(&mut runtime, &id).is_none());
        settle(&mut runtime, &executor);
        let bytes = request(&mut runtime, &id).map_or(0, |image| image.decoded_bytes());
        covers.push((bytes, id));
    }
    covers.sort_unstable();
    let [(small_bytes, small), (large_bytes, large)] = covers.as_slice() else {
        return Err("both covers load".into());
    };
    assert!(small_bytes < large_bytes);
    assert!(request(&mut runtime, large).is_some());
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = *small_bytes;
    }
    retain(&mut runtime, &HashSet::new());
    let shown = |cache: &mut Cache, id| cache.image(id).is_some();
    assert!(select(&mut runtime.state).is_some_and(|cache| shown(cache, small)));
    assert!(select(&mut runtime.state).is_some_and(|cache| !shown(cache, large)));
    Ok(())
}

#[test]
fn ids_that_share_an_image_count_once_and_visible_covers_stay_recent()
-> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) =
        open(|id| Ok(if id.as_ref() == "other" { PNG } else { WEBP }.to_vec()));
    let album = CoverArtId::try_from("album")?;
    let track = CoverArtId::try_from("track")?;
    let other = CoverArtId::try_from("other")?;
    for id in [&album, &track, &other] {
        assert!(request(&mut runtime, id).is_none());
        settle(&mut runtime, &executor);
    }
    retain(&mut runtime, &HashSet::from([album.clone(), track.clone()]));
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = [&album, &other]
            .into_iter()
            .filter_map(|id| cache.image(id))
            .map(Image::decoded_bytes)
            .max()
            .unwrap_or_default();
    }
    retain(&mut runtime, &HashSet::new());
    for (id, kept) in [(&album, true), (&track, true), (&other, false)] {
        assert_eq!(
            select(&mut runtime.state).map(|cache| cache.image(id).is_some()),
            Some(kept),
            "{id}"
        );
    }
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
    let before = executor.pending();
    assert_eq!(tint(&mut runtime), Some(CoverTint::Pending));
    assert_eq!(tint(&mut runtime), Some(CoverTint::Pending));
    assert_eq!(executor.pending(), before + 1);
    executor.release();
    runtime.frame(FRAME);
    assert!(
        matches!(tint(&mut runtime), Some(CoverTint::Ready(colors)) if colors.iter().count() == MOST_COLORS)
    );
    Ok(())
}

#[test]
fn a_requested_tint_starts_once_the_cover_loads() -> Result<(), Box<dyn std::error::Error>> {
    let (mut runtime, executor, _) = open(|_| Ok(PNG.to_vec()));
    let id = CoverArtId::try_from(FIRST_COVER)?;
    executor.hold(COLORS_TASK);
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.request_colors(&id)),
        Some(CoverTint::Pending)
    );
    settle(&mut runtime, &executor);
    assert_eq!(
        select(&mut runtime.state).map(|cache| cache.tint(&id)),
        Some(CoverTint::Pending)
    );
    executor.release();
    runtime.frame(FRAME);
    assert!(matches!(
        select(&mut runtime.state).map(|cache| cache.tint(&id)),
        Some(CoverTint::Ready(_))
    ));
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

#[test]
fn a_failed_cover_still_on_screen_is_requested_again_when_the_retry_ends()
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
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.show("grid", HashSet::from([id.clone()]));
        }
    });
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 1);
    assert!(request(&mut runtime, &id).is_none());
    executor.advance(COVER_RETRY_DELAY);
    runtime.frame(FRAME);
    settle(&mut runtime, &executor);
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert!(request(&mut runtime, &id).is_some());
    Ok(())
}

#[test]
fn hiding_an_area_forgets_its_covers_and_keeps_the_rest() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut runtime, executor, _) =
        open(|id| Ok(if id.as_ref() == "grid" { PNG } else { WEBP }.to_vec()));
    let grid = CoverArtId::try_from("grid")?;
    let table = CoverArtId::try_from("table")?;
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = 0;
    }
    for (area, id) in [("grid", &grid), ("table", &table)] {
        runtime.update(|state, _| {
            if let Some(cache) = select(state) {
                cache.show(area, HashSet::from([id.clone()]));
            }
        });
        settle(&mut runtime, &executor);
    }
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.hide("grid");
        }
    });
    let cache = select(&mut runtime.state).ok_or("the cache is available")?;
    assert!(cache.image(&grid).is_none());
    assert!(cache.image(&table).is_some());
    assert!(!cache.shown.contains_key(&CoverArea::new("grid")));
    Ok(())
}

#[test]
fn a_late_unmount_of_a_replaced_area_keeps_the_new_covers() -> Result<(), Box<dyn std::error::Error>>
{
    let (mut runtime, executor, _) =
        open(|id| Ok(if id.as_ref() == "old" { PNG } else { WEBP }.to_vec()));
    let old = CoverArtId::try_from("old")?;
    let new = CoverArtId::try_from("new")?;
    let old_area = CoverArea::owned("album-grid", 1);
    let new_area = CoverArea::owned("album-grid", 2);
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = 0;
    }
    for (area, id) in [(old_area, &old), (new_area, &new)] {
        runtime.update(|state, _| {
            if let Some(cache) = select(state) {
                cache.show(area, HashSet::from([id.clone()]));
            }
        });
        settle(&mut runtime, &executor);
    }
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.hide(old_area);
        }
    });
    let cache = select(&mut runtime.state).ok_or("the cache is available")?;
    assert!(cache.image(&old).is_none());
    assert!(cache.image(&new).is_some());
    assert!(cache.shown.contains_key(&new_area));
    assert!(!cache.shown.contains_key(&old_area));
    Ok(())
}

#[test]
fn covers_of_one_area_stay_while_another_area_scrolls() -> Result<(), Box<dyn std::error::Error>> {
    let table = CoverArtId::try_from("table")?;
    let grid = CoverArtId::try_from("grid")?;
    let next = CoverArtId::try_from("next")?;
    let (mut runtime, executor, _) = open(|id| {
        Ok(match id.as_ref() {
            "table" => PNG,
            "grid" => WEBP,
            _ => JPEG,
        }
        .to_vec())
    });
    if let Some(cache) = select(&mut runtime.state) {
        cache.decoded_budget = 0;
    }
    for (area, id) in [("table", &table), ("grid", &grid), ("grid", &next)] {
        runtime.update(|state, _| {
            if let Some(cache) = select(state) {
                cache.show(area, HashSet::from([id.clone()]));
            }
        });
        settle(&mut runtime, &executor);
    }
    let cache = select(&mut runtime.state).ok_or("the cache is available")?;
    assert!(cache.image(&table).is_some());
    assert!(cache.image(&grid).is_none());
    assert!(cache.image(&next).is_some());
    Ok(())
}
