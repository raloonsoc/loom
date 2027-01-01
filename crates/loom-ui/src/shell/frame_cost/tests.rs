use std::collections::HashMap;
use std::num::NonZeroU32;

use loom_domain::CoverArtId;
use rune::{Env, Runtime};

use super::{
    ALBUM_PAGE, ARTIST_PAGE, Failure, Motion, NOW_PLAYING, SCENES, Scene, WHEEL_STEP, library,
    scroll,
};
use crate::MusicLibrary;
use crate::shell::Shell;
use crate::shell::player_bar::backdrop::DRIFT_FRAME;
use crate::shell::test_support::settle;

const SIZE: (f32, f32) = (1920.0, 1080.0);
const WHEEL_TURNS: u8 = 20;
const SHORTEST_SHIFT: f32 = 200.0;
const DRIFTED_FRAMES: u8 = 20;
const PNG_WIDTH: std::ops::Range<usize> = 16..20;

fn tops(runtime: &Runtime<Shell>) -> HashMap<String, f32> {
    runtime
        .elements()
        .into_iter()
        .filter_map(|element| Some((element.key?, element.rect[1])))
        .collect()
}

#[test]
fn a_scene_that_opens_another_page_is_not_measured() -> Result<(), Failure> {
    let lost = Scene {
        landmarks: ARTIST_PAGE.landmarks,
        ..ALBUM_PAGE
    };
    let mut stage = lost.stage()?;
    let mut runtime = stage.app.headless_runtime(SIZE, Env::default());
    assert!(stage.backstage.open(&mut runtime).is_err());
    Ok(())
}

#[test]
fn every_page_that_is_measured_scrolling_can_scroll() -> Result<(), Failure> {
    for scene in SCENES
        .iter()
        .filter(|scene| scene.motions.contains(&Motion::Scrolling))
    {
        let mut stage = scene.stage()?;
        let mut runtime = stage.app.headless_runtime(SIZE, Env::default());
        stage.backstage.open(&mut runtime)?;
        settle(&mut runtime);
        let before = tops(&runtime);
        for _ in 0..WHEEL_TURNS {
            scroll(&mut runtime, SIZE, -WHEEL_STEP);
        }
        settle(&mut runtime);
        let shift = tops(&runtime)
            .into_iter()
            .filter_map(|(key, top)| before.get(&key).map(|old| old - top))
            .fold(0.0, f32::max);
        assert!(shift > SHORTEST_SHIFT, "{} moves only {shift}", scene.name);
    }
    Ok(())
}

#[test]
fn the_colors_of_now_playing_move_while_a_song_plays() -> Result<(), Failure> {
    let mut stage = NOW_PLAYING.stage()?;
    let mut runtime = stage.app.headless_runtime(SIZE, Env::default());
    stage.backstage.open(&mut runtime)?;
    settle(&mut runtime);
    let before = colors(&runtime);
    assert!(before.is_some(), "the colors of the cover show");
    for _ in 0..DRIFTED_FRAMES {
        stage.backstage.pass(&mut runtime, DRIFT_FRAME);
        runtime.frame(DRIFT_FRAME.as_secs_f64());
    }
    assert_ne!(colors(&runtime), before);
    Ok(())
}

fn colors(runtime: &Runtime<Shell>) -> Option<Vec<u8>> {
    runtime
        .state
        .player()
        .map(|player| player.backdrop.colors_shown())
}

#[test]
fn measured_covers_are_as_large_as_the_app_asks_for() -> Result<(), Failure> {
    let cover = CoverArtId::try_from("cover-0")?;
    for size in [400, 1200] {
        let asked = NonZeroU32::new(size).ok_or("a cover has a size")?;
        let png = library().cover_art(&cover, asked)?;
        assert_eq!(&png[PNG_WIDTH], size.to_be_bytes());
    }
    Ok(())
}
