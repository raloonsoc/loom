use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{AlbumId, Favorite, PlaybackQueue, PlaybackState, Rating, ShuffleMode, TrackId};
use loom_subsonic::StarTarget;
use rune::{Key, KeyEvent, Mods, Runtime};

mod covers;
mod edits;
mod header;
mod loading;
mod menus;

use super::header::{PLAY_ID, SHUFFLE_ID};
use super::tracks::{heart_id, track_id};
use super::{AlbumPage, FILTER_ID};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    FEATURED_ARTIST, FEATURING_TRACK, FakeConnector, FakeLibrary, TRACKS_PER_ALBUM,
};
use crate::shell::Shell;
use crate::shell::test_support::{click, open_album_page};
use crate::shell::title_bar::FILTER_CLEAR_ID;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const FIRST_ALBUM: &str = "album-0";

const THIRD_TRACK: usize = 2;

const LAST_TRACK: usize = TRACKS_PER_ALBUM - 1;

const LAST_TRACK_QUERY: &str = "track 4";

fn page(runtime: &Runtime<Shell>) -> Option<&AlbumPage> {
    runtime.state.browser()?.album.as_ref()
}

fn track_target(index: usize) -> Option<StarTarget> {
    TrackId::try_from(format!("{FIRST_ALBUM}-track-{index}"))
        .ok()
        .map(StarTarget::Track)
}

fn album_target() -> Option<StarTarget> {
    AlbumId::try_from(FIRST_ALBUM).ok().map(StarTarget::Album)
}

fn favorite_of(runtime: &Runtime<Shell>, index: usize) -> Option<Favorite> {
    let browser = runtime.state.browser()?;
    let album = browser.album.as_ref()?.loaded()?;
    let track = album.tracks.get(index)?;
    Some(
        browser
            .annotations
            .favorite_for(&StarTarget::Track(track.id.clone()), track.favorite),
    )
}

fn rating_of(runtime: &Runtime<Shell>, index: usize) -> Option<Rating> {
    let browser = runtime.state.browser()?;
    let album = browser.album.as_ref()?.loaded()?;
    let track = album.tracks.get(index)?;
    Some(
        browser
            .annotations
            .rating_for(&StarTarget::Track(track.id.clone()), track.rating),
    )
}

fn album_favorite(runtime: &Runtime<Shell>) -> Option<Favorite> {
    let browser = runtime.state.browser()?;
    let album = browser.album.as_ref()?.loaded()?;
    Some(browser.annotations.favorite_for(
        &StarTarget::Album(album.album.id.clone()),
        album.album.favorite,
    ))
}

fn album_rating(runtime: &Runtime<Shell>) -> Option<Rating> {
    let browser = runtime.state.browser()?;
    let album = browser.album.as_ref()?.loaded()?;
    Some(browser.annotations.rating_for(
        &StarTarget::Album(album.album.id.clone()),
        album.album.rating,
    ))
}

fn last_play(connector: &FakeConnector) -> Option<PlaybackQueue> {
    connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        })
}

fn expected_queue(start: usize) -> Option<PlaybackQueue> {
    let album = AlbumId::try_from(FIRST_ALBUM).ok()?;
    let tracks = FakeLibrary::tracks(&album).ok()?;
    PlaybackQueue::new(tracks, start).ok()
}

fn click_heart(runtime: &mut Runtime<Shell>, position: usize) {
    click(runtime, &heart_id(position));
}

fn open_index(library: FakeLibrary, index: usize) -> Option<Opened> {
    open_album_page(library, &format!("album-{index}"))
}

fn top(runtime: &Runtime<Shell>, key: &str) -> Option<f32> {
    runtime.presented(key).map(|(rect, _)| rect[1])
}

fn texts(runtime: &Runtime<Shell>) -> Option<(String, String)> {
    let album = page(runtime)?.loaded()?;
    Some((album.eyebrow.clone(), album.details.clone()))
}

fn right_click(runtime: &mut Runtime<Shell>, key: &str) {
    let Some((x, y)) = runtime.find(key) else {
        unreachable!("the element is present");
    };
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    runtime.frame(0.0);
}

#[test]
fn opens_an_album_with_its_tracks_from_the_grid() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(page) = page(&runtime) else {
        unreachable!("the album opens");
    };
    assert_eq!(page.track_count(), TRACKS_PER_ALBUM);
}

#[test]
fn featuring_artists_show_apart_from_the_title() {
    let Some((runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    let Some(page) = page(&runtime) else {
        unreachable!("the album opens");
    };
    let Some(album) = page.loaded() else {
        unreachable!("the album loads");
    };
    let row = album
        .rows
        .get(FEATURING_TRACK)
        .map(|row| (row.title.clone(), row.featuring.clone()));
    assert_eq!(
        row,
        Some((
            format!("Track {FEATURING_TRACK}"),
            Some(format!("feat. {FEATURED_ARTIST}"))
        ))
    );
}

#[test]
fn activating_the_third_track_queues_the_whole_album_from_it() {
    let Some((mut runtime, _executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_id(THIRD_TRACK));
    let expected = expected_queue(THIRD_TRACK);
    assert!(expected.is_some(), "the expected queue is valid");
    assert_eq!(
        connector.player.commands(),
        expected.map(Command::Play).into_iter().collect::<Vec<_>>()
    );
}

#[test]
fn the_play_button_starts_the_album_from_its_first_track() {
    let Some((mut runtime, _executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, PLAY_ID);
    assert_eq!(
        connector.player.commands(),
        expected_queue(0)
            .map(Command::Play)
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn shuffle_plays_the_album_with_shuffle_on() {
    let Some((mut runtime, _executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, SHUFFLE_ID);
    let queue = last_play(&connector);
    assert_eq!(
        queue.as_ref().map(PlaybackQueue::shuffle_mode),
        Some(ShuffleMode::On)
    );
    assert_eq!(
        queue.map(|queue| queue.upcoming().count() + 1),
        Some(TRACKS_PER_ALBUM)
    );
}

#[test]
fn only_the_playing_track_is_highlighted() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &track_id(THIRD_TRACK));
    let started = TrackId::try_from(format!("{FIRST_ALBUM}-track-{THIRD_TRACK}")).ok();
    assert!(started.is_some(), "the track id is valid");
    let Some(started) = started else {
        return;
    };
    runtime.update(|shell, _| {
        if let Some(page) = shell
            .browser_mut()
            .and_then(|browser| browser.album.as_mut())
        {
            page.set_now_playing(Some((started.clone(), PlaybackState::Playing)));
        }
    });
    runtime.frame(0.0);
    let highlighted = page(&runtime).map(|page| {
        (0..TRACKS_PER_ALBUM)
            .filter(|&index| page.is_playing(index))
            .collect::<Vec<_>>()
    });
    assert_eq!(highlighted, Some(vec![THIRD_TRACK]));
}

#[test]
fn filtering_keeps_matching_tracks_and_plays_the_clicked_one() {
    let Some((mut runtime, _executor, connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, FILTER_ID);
    runtime.key(KeyEvent {
        key: Key::Text(LAST_TRACK_QUERY.to_owned()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    let visible = page(&runtime).map(AlbumPage::visible);
    assert_eq!(visible, Some(vec![LAST_TRACK]));

    click(&mut runtime, &track_id(0));
    assert_eq!(last_play(&connector), expected_queue(LAST_TRACK));
}

#[test]
fn clearing_the_filter_shows_every_track_again() {
    let Some((mut runtime, _executor, _connector)) =
        open_album_page(FakeLibrary::default(), FIRST_ALBUM)
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, FILTER_ID);
    runtime.key(KeyEvent {
        key: Key::Text(LAST_TRACK_QUERY.to_owned()),
        mods: Mods::default(),
    });
    runtime.frame(0.0);
    assert!(runtime.presented(FILTER_CLEAR_ID).is_some());
    click(&mut runtime, FILTER_CLEAR_ID);
    assert_eq!(
        runtime
            .state
            .browser()
            .and_then(|browser| browser.album.as_ref())
            .and_then(AlbumPage::ready_filter)
            .map(|edit| edit.text.clone()),
        Some(String::new())
    );
    assert_eq!(
        page(&runtime)
            .map(AlbumPage::visible)
            .map(|visible| visible.len()),
        Some(TRACKS_PER_ALBUM)
    );
    assert_eq!(runtime.presented_focus_key(), Some(FILTER_ID));
}
