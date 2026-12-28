use std::sync::Arc;
use std::time::{Duration, SystemTime};

use jiff::civil::date;
use jiff::tz::TimeZone;
use loom_domain::{
    AlbumId, ArtistCredits, CreditedArtist, Listen, ListenEnd, Settings, Track, TrackId,
};
use rune::Runtime;

use super::{home_browser, last_play_queue, reveal_and_click};
use crate::background::manual::ManualExecutor;
use crate::fixtures::{FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, SongAnswer};
use crate::shell::Shell;
use crate::shell::test_support::{library_runtime, pump, require_fixture, settle};
use crate::{ListeningHistory, ServerConnector};

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const ARTISTS: usize = 20;
const SONGS_PER_ARTIST: usize = 12;
const LONG_LIBRARY_ARTISTS: usize = 50;
const SONG_LENGTH: Duration = Duration::from_mins(3);
const HOUR: Duration = Duration::from_hours(1);
const DAY: Duration = Duration::from_hours(24);
const REPEATED_SONGS: usize = 6;
const FEW_SONGS: usize = 2;
const ON_REPEAT: &str = "On repeat";
const MIX_SUFFIX: &str = " Mix";
const LOCAL_MIXES_TASK: &str = "loom-home-local-mixes";
const LOCAL_MIXES_GRACE: Duration = Duration::from_secs(3);
const CATALOG_PAGES: usize = 40;
const MOST_LOOKUPS: usize = 100;

fn songs(artists: usize) -> Vec<Track> {
    let Some(template) = AlbumId::try_from("album-0")
        .ok()
        .and_then(|album| FakeLibrary::tracks(&album).ok())
        .and_then(|tracks| tracks.into_iter().next())
    else {
        unreachable!("the fixture album has a track");
    };
    (0..artists)
        .flat_map(|artist| (0..SONGS_PER_ARTIST).map(move |number| (artist, number)))
        .map(|(artist, number)| {
            let Ok(id) = TrackId::try_from(format!("song-{artist:03}-{number}")) else {
                unreachable!("the song id is valid");
            };
            Track {
                id,
                artists: ArtistCredits::from(CreditedArtist {
                    id: None,
                    name: format!("Singer {artist:03}"),
                }),
                duration: Some(SONG_LENGTH),
                ..template.clone()
            }
        })
        .collect()
}

fn library() -> FakeLibrary {
    FakeLibrary::default().with_song_catalog(songs(ARTISTS))
}

fn noon() -> SystemTime {
    let Some(noon) = TimeZone::system()
        .to_timestamp(date(2027, 3, 10).at(12, 0, 0, 0))
        .ok()
        .and_then(|noon| SystemTime::try_from(noon).ok())
    else {
        unreachable!("noon exists in every time zone");
    };
    noon
}

fn heard(song: &Track, started_at: SystemTime, end: ListenEnd) -> Listen {
    let heard = if end == ListenEnd::Skipped {
        Duration::from_secs(5)
    } else {
        SONG_LENGTH
    };
    Listen {
        track: song.id.clone(),
        started_at,
        heard,
        length: Some(SONG_LENGTH),
        end,
    }
}

fn repeated(count: usize) -> Vec<Listen> {
    songs(ARTISTS)
        .iter()
        .take(count)
        .flat_map(|song| {
            [
                heard(song, noon() - DAY, ListenEnd::Finished),
                heard(song, noon() - DAY * 2, ListenEnd::Finished),
            ]
        })
        .collect()
}

fn keep(connector: &FakeConnector, listens: &[Listen]) {
    for listen in listens {
        assert!(connector.history.keep(listen).is_ok());
    }
}

fn visit(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, at: SystemTime) {
    runtime.update(|shell, _| shell.reload_home_at(at));
    pump(runtime, executor);
    settle(runtime);
}

fn opened_with(library: FakeLibrary, history: &[Listen], broken: bool) -> Opened {
    let connector = Arc::new(FakeConnector::with_library(library));
    keep(&connector, history);
    if broken {
        connector.history.break_down();
    }
    let connection: Arc<dyn ServerConnector> = Arc::clone(&connector) as _;
    let (mut runtime, executor) = require_fixture(library_runtime(connection, Settings::default()));
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    visit(&mut runtime, &executor, noon());
    (runtime, executor, connector)
}

fn opened(library: FakeLibrary) -> Opened {
    opened_with(library, &[], false)
}

fn titles(runtime: &Runtime<Shell>) -> Vec<String> {
    home_browser(runtime)
        .home
        .cards()
        .map(|card| card.title.clone())
        .collect()
}

fn card_songs(runtime: &Runtime<Shell>) -> Vec<Vec<TrackId>> {
    home_browser(runtime)
        .home
        .cards()
        .map(|card| card.tracks.iter().map(|track| track.id.clone()).collect())
        .collect()
}

fn shows_daily_mixes(runtime: &Runtime<Shell>) -> bool {
    let songs: Vec<TrackId> = card_songs(runtime).concat();
    !songs.is_empty() && songs.iter().all(|id| id.as_ref().starts_with("song-"))
}

fn shows_similar_song_mixes(runtime: &Runtime<Shell>) -> bool {
    let home = &home_browser(runtime).home;
    home.cards().next().is_some()
        && home.cards().flat_map(|card| &card.tracks).all(|track| {
            track
                .artists
                .display
                .as_deref()
                .is_some_and(|artist| artist.starts_with(MIX_ARTIST_PREFIX))
        })
}

#[test]
fn a_library_that_lists_its_songs_gets_daily_mixes_without_any_history() {
    let (runtime, _, _) = opened(library());

    let titles = titles(&runtime);
    assert_eq!(titles.len(), 4);
    assert!(titles.iter().all(|title| title.ends_with(MIX_SUFFIX)));
    assert!(shows_daily_mixes(&runtime));
}

#[test]
fn a_server_that_lists_no_songs_keeps_the_similar_song_mixes() {
    let (runtime, _, _) = opened(FakeLibrary::default());

    assert!(shows_similar_song_mixes(&runtime));
}

#[test]
fn a_listing_that_could_not_be_reached_is_tried_again_on_the_next_visit() {
    let library = library();
    library.answer_songs(SongAnswer::Unreachable);
    let (mut runtime, executor, connector) = opened(library);
    assert!(shows_similar_song_mixes(&runtime));

    connector.library.answer_songs(SongAnswer::Listed);
    visit(&mut runtime, &executor, noon() + HOUR);

    assert!(shows_daily_mixes(&runtime));
}

#[test]
fn a_server_that_rejects_the_listing_is_not_asked_again_the_same_day() {
    let library = library();
    library.answer_songs(SongAnswer::Rejected);
    let (mut runtime, executor, connector) = opened(library);
    let asked = connector.library.song_requests().len();

    visit(&mut runtime, &executor, noon() + HOUR);

    assert!(shows_similar_song_mixes(&runtime));
    assert_eq!(connector.library.song_requests().len(), asked);
}

#[test]
fn the_songs_are_listed_once_for_every_visit_of_the_day() {
    let (mut runtime, executor, connector) = opened(library());
    let asked = connector.library.song_requests().len();

    visit(&mut runtime, &executor, noon() + HOUR);
    visit(&mut runtime, &executor, noon() + HOUR * 2);

    assert_eq!(connector.library.song_requests().len(), asked);
}

#[test]
fn a_long_library_is_listed_page_by_page() {
    let library = FakeLibrary::default().with_song_catalog(songs(LONG_LIBRARY_ARTISTS));
    let (_, _, connector) = opened(library);

    let offsets: Vec<u32> = connector
        .library
        .song_requests()
        .iter()
        .map(|page| page.offset())
        .collect();

    assert!(offsets.ends_with(&[0, 500, 600]));
}

#[test]
fn a_server_that_sends_short_pages_still_lists_the_whole_library() {
    let library = FakeLibrary::default()
        .with_song_catalog(songs(ARTISTS))
        .with_song_page_limit(100);
    let (_, _, connector) = opened(library);

    let offsets: Vec<u32> = connector
        .library
        .song_requests()
        .iter()
        .map(|page| page.offset())
        .collect();

    assert!(offsets.ends_with(&[0, 100, 200, 240]));
}

#[test]
fn choosing_another_music_folder_lists_the_songs_again() {
    let library = FakeLibrary::with_music_folders().with_song_catalog(songs(ARTISTS));
    let (mut runtime, executor, connector) = opened(library);
    let asked = connector.library.song_requests().len();
    let folder = require_fixture(
        home_browser(&runtime)
            .folders
            .choices()
            .first()
            .map(|folder| folder.id.clone()),
    );

    runtime.update(|shell, _| shell.choose_music_folder(Some(folder)));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    let offsets: Vec<u32> = connector
        .library
        .song_requests()
        .iter()
        .skip(asked)
        .map(|page| page.offset())
        .collect();
    assert_eq!(offsets, [0, 240]);
    assert!(shows_daily_mixes(&runtime));
}

#[test]
fn songs_played_again_and_again_get_an_on_repeat_card_that_plays_them() {
    let (mut runtime, executor, connector) =
        opened_with(library(), &repeated(REPEATED_SONGS), false);
    let titles = titles(&runtime);
    assert_eq!(titles.last().map(String::as_str), Some(ON_REPEAT));
    let position = titles.len() - 1;

    reveal_and_click(&mut runtime, &executor, &format!("home-mix-{position}"));

    let queue = require_fixture(last_play_queue(&connector));
    let first = require_fixture(queue.current());
    assert!(
        repeated(REPEATED_SONGS)
            .iter()
            .any(|listen| listen.track == first.id)
    );
}

#[test]
fn a_few_replayed_songs_are_not_enough_for_an_on_repeat_card() {
    let (runtime, _, _) = opened_with(library(), &repeated(FEW_SONGS), false);

    assert!(!titles(&runtime).iter().any(|title| title == ON_REPEAT));
}

#[test]
fn a_history_that_cannot_be_read_keeps_the_similar_song_mixes() {
    let (runtime, _, _) = opened_with(library(), &[], true);

    assert!(shows_similar_song_mixes(&runtime));
}

#[test]
fn the_mixes_stay_the_same_all_day_and_change_the_next() {
    let (mut runtime, executor, connector) = opened(library());
    let morning = card_songs(&runtime);
    let skips: Vec<Listen> = songs(ARTISTS)
        .iter()
        .filter(|song| morning.concat().contains(&song.id))
        .map(|song| heard(song, noon() + HOUR, ListenEnd::Skipped))
        .collect();
    keep(&connector, &skips);

    visit(&mut runtime, &executor, noon() + HOUR * 2);
    assert_eq!(card_songs(&runtime), morning);

    visit(&mut runtime, &executor, noon() + DAY);
    assert_ne!(card_songs(&runtime), morning);
}

#[test]
fn a_slow_listing_shows_the_similar_song_mixes_until_the_daily_ones_are_ready() {
    let connection: Arc<dyn ServerConnector> = Arc::new(FakeConnector::with_library(library()));
    let (mut runtime, executor) = require_fixture(library_runtime(connection, Settings::default()));
    executor.hold(LOCAL_MIXES_TASK);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert_eq!(titles(&runtime), Vec::<String>::new());

    executor.advance(LOCAL_MIXES_GRACE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(shows_similar_song_mixes(&runtime));

    executor.release();
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(shows_daily_mixes(&runtime));
}

#[test]
fn daily_mixes_that_are_ready_in_time_stay_after_the_wait() {
    let (mut runtime, executor, _) = opened(library());
    let daily = card_songs(&runtime);

    executor.advance(LOCAL_MIXES_GRACE);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(card_songs(&runtime), daily);
}

fn cut_short_after(songs_listed: usize) -> FakeLibrary {
    library().with_song_page_limit(songs_listed / CATALOG_PAGES)
}

fn next_day_lookups((runtime, executor, connector): &mut Opened) -> Vec<TrackId> {
    let before = connector.library.song_lookups().len();
    visit(runtime, executor, noon() + DAY);
    connector.library.song_lookups().split_off(before)
}

fn replays(songs: &[Track], times: u32) -> Vec<Listen> {
    songs
        .iter()
        .flat_map(|song| {
            (1..=times).map(|days| heard(song, noon() - DAY * days, ListenEnd::Finished))
        })
        .collect()
}

#[test]
fn songs_beyond_the_listed_ones_still_reach_on_repeat() {
    let beyond = songs(ARTISTS).split_off(200);
    let played = &beyond[..REPEATED_SONGS];
    let mut opened = opened_with(cut_short_after(200), &replays(played, 2), false);
    let lookups = next_day_lookups(&mut opened);
    let (runtime, ..) = opened;

    assert_eq!(titles(&runtime).last().map(String::as_str), Some(ON_REPEAT));
    let mut on_repeat = card_songs(&runtime).pop().unwrap_or_default();
    on_repeat.sort();
    let mut expected: Vec<TrackId> = played.iter().map(|song| song.id.clone()).collect();
    expected.sort();
    assert_eq!(on_repeat, expected);
    assert_eq!(lookups.len(), REPEATED_SONGS);
}

#[test]
fn the_most_played_songs_are_looked_up_first_and_only_so_many() {
    let beyond = songs(ARTISTS).split_off(40);
    let mut listens = replays(&beyond, 1);
    let Some(favorite) = beyond.last() else {
        unreachable!("the library goes beyond the listed songs");
    };
    listens.extend(replays(std::slice::from_ref(favorite), 3));
    let mut opened = opened_with(cut_short_after(40), &listens, false);

    let lookups = next_day_lookups(&mut opened);
    assert_eq!(lookups.first(), Some(&favorite.id));
    assert_eq!(lookups.len(), MOST_LOOKUPS);
}

#[test]
fn a_song_the_server_no_longer_has_does_not_stop_the_others() {
    let beyond = songs(ARTISTS).split_off(200);
    let Ok(gone) = TrackId::try_from("song-gone") else {
        unreachable!("the song id is valid");
    };
    let mut listens = replays(&beyond[..REPEATED_SONGS], 2);
    listens.extend(replays(
        &[Track {
            id: gone.clone(),
            ..beyond[0].clone()
        }],
        5,
    ));
    let (runtime, _, connector) = opened_with(cut_short_after(200), &listens, false);

    assert_eq!(connector.library.song_lookups().first(), Some(&gone));
    assert_eq!(titles(&runtime).last().map(String::as_str), Some(ON_REPEAT));
}

#[test]
fn a_library_listed_in_full_looks_up_no_songs() {
    let Ok(gone) = TrackId::try_from("song-gone") else {
        unreachable!("the song id is valid");
    };
    let mut song = songs(1);
    song[0].id = gone;
    let (_, _, connector) = opened_with(library(), &replays(&song[..1], 2), false);

    assert_eq!(connector.library.song_lookups(), []);
}

#[test]
fn skipped_songs_beyond_the_listed_ones_are_not_looked_up() {
    let beyond = songs(ARTISTS).split_off(200);
    let skips: Vec<Listen> = beyond
        .iter()
        .map(|song| heard(song, noon() - DAY, ListenEnd::Skipped))
        .collect();
    let (_, _, connector) = opened_with(cut_short_after(200), &skips, false);

    assert_eq!(connector.library.song_lookups(), []);
}

#[test]
fn a_music_folder_never_gets_songs_from_outside_it() {
    let library = FakeLibrary::with_music_folders()
        .with_song_catalog(songs(ARTISTS))
        .with_song_page_limit(200 / CATALOG_PAGES);
    let beyond = songs(ARTISTS).split_off(200);
    let (mut runtime, executor, connector) =
        opened_with(library, &replays(&beyond[..REPEATED_SONGS], 2), false);
    let before = connector.library.song_lookups().len();
    let folder = require_fixture(
        home_browser(&runtime)
            .folders
            .choices()
            .first()
            .map(|folder| folder.id.clone()),
    );

    runtime.update(|shell, _| shell.choose_music_folder(Some(folder)));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(connector.library.song_lookups().len(), before);
}
