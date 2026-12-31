use std::io;
use std::thread;
use std::time::{Duration, Instant};

use loom_domain::Theme;
use rune::Image;

use super::{ALBUM_SCENE, TestResult, captures, pixels};
use crate::shell::Shell;

const LONGEST_UPLOAD: Duration = Duration::from_secs(10);
const UPLOAD_CHECK: Duration = Duration::from_millis(1);
const LARGEST_SHARED_SIDE: u32 = 512;
const CHANNELS: usize = 4;
const ACROSS: usize = 2;
const DOWN: usize = 8;

pub(super) fn wait_for_upload(shell: &Shell) -> TestResult {
    let mut pictures = shell.window_pictures();
    pictures.retain(uploads_on_its_own);
    for picture in &pictures {
        picture.warm();
    }
    let started = Instant::now();
    while !pictures.iter().all(Image::is_resident) {
        if started.elapsed() > LONGEST_UPLOAD {
            return Err(io::Error::other("the pictures never reached the graphics card").into());
        }
        thread::sleep(UPLOAD_CHECK);
    }
    Ok(())
}

fn uploads_on_its_own(picture: &Image) -> bool {
    picture
        .size()
        .is_some_and(|size| size.into_iter().any(|side| side > LARGEST_SHARED_SIDE))
}

#[test]
#[cfg_attr(
    windows,
    ignore = "the Windows software GPU can crash the test process"
)]
fn the_capture_of_an_album_shows_its_picture() -> TestResult {
    let (capture, route) = captures()
        .find(|(capture, _)| {
            capture.scene.name == ALBUM_SCENE && capture.appearance == Theme::Light
        })
        .ok_or("the album has a capture")?;
    let Some(frame) = pixels(capture, route, true)? else {
        return Ok(());
    };
    let (width, height) = (
        usize::try_from(frame.width)?,
        usize::try_from(frame.height)?,
    );
    let above_the_title = frame
        .bytes
        .chunks(CHANNELS)
        .skip(width * (height / DOWN))
        .take(width)
        .skip(width / ACROSS);
    let mut colors: Vec<_> = above_the_title.collect();
    colors.dedup();
    assert!(colors.len() > 1, "the header has a single color");
    Ok(())
}
