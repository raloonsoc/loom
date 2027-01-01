use std::fs::File;
use std::io::{self, Write};
use std::time::SystemTime;

use loom_domain::ServerId;
use loom_subsonic::RequestError;

use crate::fixtures::TemporaryCovers;

use super::*;

const AREA: &str = "grid";
const DAY: Duration = Duration::from_hours(24);
const OTHER_SERVER_COVERS: usize = MAX_DOWNLOADS;

type Failure = Box<dyn std::error::Error>;
type Answer = Arc<Mutex<Option<&'static [u8]>>>;

struct Opened {
    runtime: Runtime<TestState>,
    executor: Arc<ManualExecutor>,
    calls: Arc<AtomicUsize>,
    answer: Answer,
}

fn open_with(covers: &TemporaryCovers, answer: Option<&'static [u8]>) -> Result<Opened, Failure> {
    let calls = Arc::new(AtomicUsize::new(0));
    let answer = Arc::new(Mutex::new(answer));
    let count = Arc::clone(&calls);
    let current = Arc::clone(&answer);
    let kept = KeptCovers::open(covers.open(), ServerId::try_from("server-1")?);
    let (runtime, executor, _) = open_kept(
        move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
            current
                .lock()
                .ok()
                .and_then(|answer| *answer)
                .map(<[u8]>::to_vec)
                .ok_or(SubsonicError::Request(RequestError::Connection))
        },
        Some(kept),
    );
    Ok(Opened {
        runtime,
        executor,
        calls,
        answer,
    })
}

impl Opened {
    fn show(&mut self, ids: &[&CoverArtId]) {
        let ids: HashSet<CoverArtId> = ids.iter().copied().cloned().collect();
        self.runtime.update(move |state, _| {
            if let Some(cache) = select(state) {
                cache.show(AREA, ids);
            }
        });
    }

    fn settle(&mut self) {
        settle(&mut self.runtime, &self.executor);
        settle(&mut self.runtime, &self.executor);
    }

    fn image(&self, id: &CoverArtId) -> Option<Image> {
        self.runtime.state.cache.as_ref()?.image(id).cloned()
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

fn seen_before(id: &CoverArtId) -> Result<TemporaryCovers, Failure> {
    let covers = TemporaryCovers::default();
    let mut opened = open_with(&covers, Some(PNG))?;
    opened.show(&[id]);
    opened.settle();
    assert_eq!(opened.calls(), 1);
    Ok(covers)
}

fn a_day_passes(covers: &TemporaryCovers) -> Result<(), Failure> {
    let yesterday = SystemTime::now()
        .checked_sub(DAY)
        .ok_or("yesterday is a valid date")?;
    assert_eq!(covers.rewrite(|file| file.set_modified(yesterday))?, 1);
    Ok(())
}

#[test]
fn a_cover_seen_before_does_not_need_the_server() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    let mut opened = open_with(&covers, None)?;

    opened.show(&[&id]);
    opened.settle();

    assert!(opened.image(&id).is_some());
    assert_eq!(opened.calls(), 0);
    Ok(())
}

#[test]
fn a_kept_cover_does_not_wait_behind_the_downloads() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    let mut opened = open_with(&covers, None)?;
    let others = (0..OTHER_SERVER_COVERS)
        .map(|index| CoverArtId::try_from(format!("other-{index}")))
        .collect::<Result<Vec<_>, _>>()?;
    opened.show(&others.iter().collect::<Vec<_>>());

    opened.show(&others.iter().chain([&id]).collect::<Vec<_>>());

    let waiting = opened
        .runtime
        .state
        .cache
        .as_ref()
        .map(|cache| cache.waiting.len());
    assert_eq!(waiting, Some(0));
    opened.settle();
    assert!(opened.image(&id).is_some());
    Ok(())
}

#[test]
fn a_cover_of_yesterday_is_checked_once_and_stays_when_it_is_the_same() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    a_day_passes(&covers)?;
    let mut opened = open_with(&covers, Some(PNG))?;

    opened.show(&[&id]);
    settle(&mut opened.runtime, &opened.executor);
    let image = opened.image(&id);
    opened.settle();
    opened.show(&[&id]);
    opened.settle();

    assert!(image.is_some());
    assert_eq!(
        opened.image(&id).as_ref().map(Image::id),
        image.as_ref().map(Image::id)
    );
    assert_eq!(opened.calls(), 1);

    let mut again = open_with(&covers, Some(PNG))?;
    again.show(&[&id]);
    again.settle();
    assert_eq!(again.calls(), 0);
    Ok(())
}

#[test]
fn a_cover_that_changed_on_the_server_replaces_the_kept_one() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    let mut before = open_with(&covers, None)?;
    before.show(&[&id]);
    before.settle();
    a_day_passes(&covers)?;
    let mut opened = open_with(&covers, Some(JPEG))?;

    opened.show(&[&id]);
    opened.settle();

    let size = |opened: &Opened| {
        let cache = opened.runtime.state.cache.as_ref()?;
        cache.image(&id).map(Image::decoded_bytes)
    };
    assert!(size(&opened).is_some());
    assert_ne!(size(&opened), size(&before));

    let mut again = open_with(&covers, None)?;
    again.show(&[&id]);
    again.settle();
    assert_eq!(size(&again), size(&opened));
    assert_eq!(again.calls(), 0);
    Ok(())
}

#[test]
fn without_an_answer_the_kept_cover_stays_until_the_server_is_back() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    a_day_passes(&covers)?;
    let mut opened = open_with(&covers, None)?;
    opened.show(&[&id]);
    opened.settle();
    opened.show(&[&id]);
    opened.settle();
    assert!(opened.image(&id).is_some());
    assert_eq!(opened.calls(), 1);

    *opened
        .answer
        .lock()
        .map_err(|_| "the answer is available")? = Some(PNG);
    opened.runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.retry_failed();
        }
    });
    opened.settle();

    assert_eq!(opened.calls(), 2);
    Ok(())
}

#[test]
fn a_damaged_cover_is_downloaded_again() -> Result<(), Failure> {
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let covers = seen_before(&id)?;
    assert_eq!(covers.rewrite(damage)?, 1);
    let mut opened = open_with(&covers, Some(PNG))?;

    opened.show(&[&id]);
    opened.settle();

    assert!(opened.image(&id).is_some());
    assert_eq!(opened.calls(), 1);
    Ok(())
}

fn damage(mut file: &File) -> io::Result<()> {
    file.set_len(0)?;
    file.write_all(NON_IMAGE)
}

#[test]
fn a_cover_only_on_the_graphics_card_is_read_from_this_computer() -> Result<(), Failure> {
    let covers = TemporaryCovers::default();
    let id = CoverArtId::try_from(FIRST_COVER)?;
    let mut opened = open_with(&covers, Some(PNG))?;
    opened.show(&[&id]);
    opened.settle();
    let image = opened.image(&id).ok_or("the cover loads")?;
    let painted = image.frame_rgba(0).ok_or("it still has its pixels")?;
    let released = ImageCache::new(Arc::new(|| {})).load(NON_IMAGE.to_vec());
    assert!(released.wait().is_err());

    let cache = select(&mut opened.runtime.state).ok_or("the cache is there")?;
    let read = cache
        .pixels_of(&id, CoverSize::Standard, released)
        .read()
        .ok_or("the pixels are read again")?;
    assert_eq!(read.rgba, painted.rgba);
    assert_eq!(opened.calls(), 1, "the server is not asked again");
    Ok(())
}
