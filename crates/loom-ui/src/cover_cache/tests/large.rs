use loom_domain::IdError;
use loom_subsonic::ErrorCode;
use rune::image::encode_png_rgba8;

use super::*;

const LARGE_SIZE: u32 = 1200;
const ORIGINAL_SIZE: u32 = 3000;
const SMALL_ORIGINAL_SIZE: u32 = 600;
const PAGE: &str = "page";
const GRID: &str = "grid";
const OPAQUE_WHITE: [u8; 4] = [255; 4];

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn picture(side: u32) -> Result<Vec<u8>, SubsonicError> {
    let pixels = OPAQUE_WHITE.repeat((side * side) as usize);
    encode_png_rgba8(side, side, &pixels).map_err(|_| failure())
}

fn first_cover() -> Result<CoverArtId, IdError> {
    CoverArtId::try_from(FIRST_COVER)
}

fn show_page(runtime: &mut Runtime<TestState>, id: &CoverArtId) {
    let ids = HashSet::from([id.clone()]);
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.show_with_large(PAGE, ids, Some(id));
        }
    });
}

fn side(runtime: &mut Runtime<TestState>, id: &CoverArtId) -> Option<u32> {
    select(&mut runtime.state)
        .and_then(|cache| cache.sharpest(id)?.size())
        .map(|[width, _]| width)
}

fn standard_side(runtime: &mut Runtime<TestState>, id: &CoverArtId) -> Option<u32> {
    select(&mut runtime.state)
        .and_then(|cache| cache.image(id)?.size())
        .map(|[width, _]| width)
}

fn failure() -> SubsonicError {
    SubsonicError::Server {
        code: ErrorCode::Generic,
        message: None,
    }
}

#[test]
fn the_standard_cover_shows_until_the_large_one_arrives() -> TestResult {
    let (mut runtime, executor, _) = open_sized(|_, size| picture(size.get()));
    let id = first_cover()?;
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);

    show_page(&mut runtime, &id);
    assert_eq!(side(&mut runtime, &id), Some(REQUESTED_SIZE));
    settle(&mut runtime, &executor);
    assert_eq!(side(&mut runtime, &id), Some(LARGE_SIZE));
    assert_eq!(standard_side(&mut runtime, &id), Some(REQUESTED_SIZE));
    Ok(())
}

#[test]
fn a_large_cover_that_fails_leaves_the_standard_one_and_its_colors() -> TestResult {
    let asked = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&asked);
    let (mut runtime, executor, _) = open_sized(move |_, size| {
        if size.get() == LARGE_SIZE {
            count.fetch_add(1, Ordering::SeqCst);
            Err(failure())
        } else {
            picture(size.get())
        }
    });
    let id = first_cover()?;
    show_page(&mut runtime, &id);
    settle(&mut runtime, &executor);

    assert_eq!(asked.load(Ordering::SeqCst), 1);
    assert_eq!(side(&mut runtime, &id), Some(REQUESTED_SIZE));
    assert!(
        select(&mut runtime.state)
            .is_some_and(|cache| matches!(cache.tint(&id), CoverTint::Pending)),
        "only the standard cover decides whether there are colors"
    );
    Ok(())
}

#[test]
fn a_server_that_sends_the_original_gives_a_large_cover_of_the_size_asked_for() -> TestResult {
    let (mut runtime, executor, _) = open_sized(|_, size| {
        picture(if size.get() == LARGE_SIZE {
            ORIGINAL_SIZE
        } else {
            size.get()
        })
    });
    let id = first_cover()?;
    show_page(&mut runtime, &id);
    settle(&mut runtime, &executor);
    assert_eq!(side(&mut runtime, &id), Some(LARGE_SIZE));
    Ok(())
}

#[test]
fn a_picture_smaller_than_asked_for_keeps_its_size() -> TestResult {
    let (mut runtime, executor, _) =
        open_sized(|_, size| picture(size.get().min(SMALL_ORIGINAL_SIZE)));
    let id = first_cover()?;
    show_page(&mut runtime, &id);
    settle(&mut runtime, &executor);
    assert_eq!(side(&mut runtime, &id), Some(SMALL_ORIGINAL_SIZE));
    Ok(())
}

#[test]
fn a_large_cover_off_screen_counts_with_its_real_size() -> TestResult {
    let (mut runtime, executor, _) = open_sized(|_, size| picture(size.get()));
    let id = first_cover()?;
    show_page(&mut runtime, &id);
    settle(&mut runtime, &executor);
    assert_eq!(side(&mut runtime, &id), Some(LARGE_SIZE));

    runtime.update(|state, _| {
        let Some(cache) = select(state) else {
            return;
        };
        cache.decoded_budget = cache
            .sharpest(&id)
            .map_or(0, |image| image.decoded_bytes() - 1);
        cache.show(GRID, HashSet::from([id.clone()]));
        assert_eq!(
            cache.sharpest(&id).and_then(Image::size),
            Some([LARGE_SIZE; 2]),
            "the page is still open"
        );
        cache.hide(PAGE);
    });
    assert_eq!(side(&mut runtime, &id), Some(REQUESTED_SIZE));
    Ok(())
}

#[test]
fn an_area_that_only_shows_standard_covers_never_asks_for_a_large_one() -> TestResult {
    let (mut runtime, executor, _) = open(|_| Ok(PNG.to_vec()));
    let id = first_cover()?;
    let ids = HashSet::from([id.clone()]);
    runtime.update(|state, _| {
        if let Some(cache) = select(state) {
            cache.show(GRID, ids);
        }
    });
    settle(&mut runtime, &executor);
    assert!(request(&mut runtime, &id).is_some());
    Ok(())
}

#[test]
fn a_standard_cover_is_never_held_bigger_than_the_largest_one_painted() -> TestResult {
    let (mut runtime, executor, _) = open(|_| picture(ORIGINAL_SIZE));
    let id = first_cover()?;
    assert!(request(&mut runtime, &id).is_none());
    settle(&mut runtime, &executor);
    assert_eq!(standard_side(&mut runtime, &id), Some(LARGE_SIZE));
    Ok(())
}
