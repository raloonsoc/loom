use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{
    Album, AlbumDetail, AlbumId, ArtistId, Favorite, PlaybackQueue, PlaylistId, PlaylistSort,
    Rating, TrackId,
};
use loom_subsonic::{PlaylistChanges, StarTarget};
use rune::{Key, KeyEvent, Mods, Runtime};

use super::{Copy, Opened, albums_settings, browser, connect, copy_of, home_settings, kept};
use super::{open, open_connector, open_held, pump, settle};
use crate::background::Change;
use crate::fixtures::{ARTIST_BIOGRAPHY, FakeConnector, FakeLibrary, TRACKS_PER_ALBUM, empty_copy};
use crate::shell::Shell;
use crate::shell::action_menu::MENU_KEY;
use crate::shell::playlist_page::{NOT_CONFIRMED_NOTICE, PLAYLIST_CHANGED_NOTICE};
use crate::shell::playlist_shelf::entry_id;
use crate::shell::test_support::{click, require_fixture};
use crate::shell::track_table::TableEdit;
use crate::{MusicLibrary, PlaylistSorts};

const ALBUMS: usize = 12;
const ALBUM: &str = "album-1";
const ALBUM_TITLE: &str = "album-title";
const ALBUM_PLAY: &str = "album-play";
const FIRST_SONG: &str = "album-track-0";
const LAST_SONG: &str = "album-track-4";
const ARTIST_TITLE: &str = "artist-title";
const FIRST_ARTIST_ALBUM: &str = "artist-album-0";
const FIRST_TOP_SONG: &str = "artist-top-songs-0";
const TOP_SONGS: &str = "artist-section-top-songs";
const BIOGRAPHY: &str = "artist-section-biography";
const SHORT_PLAYLIST: usize = 1;
const SHORT_PLAYLIST_ID: &str = "playlist-1";
const FIRST_PLAYLIST_SONG: &str = "playlist-track-0";

fn library() -> FakeLibrary {
    FakeLibrary::with_albums(ALBUMS)
}

fn listing() -> FakeLibrary {
    FakeLibrary::with_albums(ALBUMS).with_listed_songs()
}

fn shows(runtime: &Runtime<Shell>, key: &str) -> bool {
    runtime.presented(key).is_some()
}

fn answer(opened: &mut Opened) {
    pump(&mut opened.0, &opened.1);
    settle(&mut opened.0);
}

fn visited(library: FakeLibrary, visit: impl Fn(&mut Opened)) -> Copy {
    let copy = empty_copy();
    let mut opened = open(library, &copy, albums_settings());
    visit(&mut opened);
    answer(&mut opened);
    copy
}

fn open_artist(runtime: &mut Runtime<Shell>, artist: &str) {
    let artist = require_fixture(ArtistId::try_from(artist).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    runtime.frame(0.0);
}

fn open_short_playlist(runtime: &mut Runtime<Shell>) {
    click(runtime, &entry_id(SHORT_PLAYLIST));
}

fn open_song_menu(runtime: &mut Runtime<Shell>, song: &str) {
    let ([x, y, width, height], _) = require_fixture(runtime.presented(song));
    let (x, y) = (x + width / 2.0, y + height / 2.0);
    runtime.secondary_down(x, y);
    runtime.secondary_up(x, y);
    settle(runtime);
    assert!(runtime.find(MENU_KEY).is_some());
}

fn press(runtime: &mut Runtime<Shell>, key: Key) {
    runtime.key(KeyEvent {
        key,
        mods: Mods::NONE,
    });
    runtime.frame(0.0);
}

fn short_playlist() -> PlaylistId {
    require_fixture(PlaylistId::try_from(SHORT_PLAYLIST_ID).ok())
}

fn playlist_songs(runtime: &Runtime<Shell>) -> Vec<String> {
    browser(runtime)
        .and_then(|browser| browser.playlist.as_ref())
        .map_or_else(Vec::new, |page| {
            let tracks = page.tracks.tracks();
            tracks.iter().map(|track| track.id.to_string()).collect()
        })
}

fn plays(opened: &Opened, album: &str) -> bool {
    let songs = AlbumId::try_from(album)
        .ok()
        .and_then(|album| FakeLibrary::tracks(&album).ok());
    let queue = songs.and_then(|songs| PlaybackQueue::new(songs, 0).ok());
    let wanted = queue.map(Command::Play);
    wanted.is_some_and(|wanted| opened.2.player.commands().contains(&wanted))
}

#[test]
fn an_album_never_opened_is_whole_from_its_first_frame() {
    let copy = copy_of(listing(), home_settings());
    let (mut runtime, ..) = open_held(listing(), &copy, albums_settings());

    click(&mut runtime, ALBUM);

    assert!(shows(&runtime, ALBUM_TITLE));
    assert!(shows(&runtime, FIRST_SONG));
    assert!(shows(&runtime, LAST_SONG));
}

#[test]
fn an_album_whose_songs_are_not_listed_shows_its_name_while_they_come() {
    let mut opened = open(library(), &empty_copy(), albums_settings());

    click(&mut opened.0, ALBUM);

    assert!(shows(&opened.0, ALBUM_TITLE));
    assert!(!shows(&opened.0, FIRST_SONG));
    answer(&mut opened);
    assert!(shows(&opened.0, FIRST_SONG));
}

#[test]
fn an_album_opened_the_last_time_is_whole_from_its_first_frame() {
    let copy = visited(library(), |opened| click(&mut opened.0, ALBUM));
    let (mut runtime, ..) = open_held(library(), &copy, albums_settings());

    click(&mut runtime, ALBUM);

    assert!(shows(&runtime, FIRST_SONG));
}

#[test]
fn the_same_answer_about_an_album_does_not_draw_it_again() {
    let copy = copy_of(listing(), home_settings());
    let mut opened = open_held(listing(), &copy, albums_settings());
    click(&mut opened.0, ALBUM);
    let album = require_fixture(AlbumId::try_from(ALBUM).ok());
    let same = require_fixture(opened.2.library.album(&album).ok());
    let renamed = AlbumDetail {
        album: Album {
            name: "Renamed".to_owned(),
            ..same.album.clone()
        },
        tracks: same.tracks.clone(),
    };

    opened.0.update(|shell, _| {
        let Some((owner, page)) = shell
            .browser()
            .and_then(|browser| Some((browser.id, browser.album.as_ref()?.id)))
        else {
            unreachable!("the album is open");
        };
        assert_eq!(
            shell.apply_album_detail(owner, page, Ok(same)),
            Change::Silent
        );
        assert_eq!(
            shell.apply_album_detail(owner, page, Ok(renamed)),
            Change::Visible
        );
    });
}

#[test]
fn a_song_no_longer_on_the_server_leaves_the_album_when_it_answers() {
    let copy = copy_of(listing(), home_settings());
    let shorter = FakeLibrary::with_albums(ALBUMS).with_tracks_per_album(TRACKS_PER_ALBUM - 1);
    let mut opened = open_held(shorter, &copy, albums_settings());
    click(&mut opened.0, ALBUM);
    assert!(shows(&opened.0, LAST_SONG));

    let (runtime, executor, _) = &mut opened;
    connect(runtime, executor);

    assert!(shows(&opened.0, FIRST_SONG));
    assert!(!shows(&opened.0, LAST_SONG));
}

#[test]
fn without_the_server_the_songs_known_stay_and_the_others_are_missed() {
    let copy = visited(library(), |opened| click(&mut opened.0, ALBUM));
    let mut opened = open_held(library(), &copy, albums_settings());
    opened.2.library.refuse_albums(true);
    click(&mut opened.0, ALBUM);
    answer(&mut opened);
    assert!(shows(&opened.0, FIRST_SONG));

    opened.0.update(|shell, _| shell.close_detail());
    settle(&mut opened.0);
    click(&mut opened.0, "album-2");
    answer(&mut opened);
    assert!(shows(&opened.0, ALBUM_TITLE));
    assert!(!shows(&opened.0, FIRST_SONG));

    opened.2.library.refuse_albums(false);
    click(&mut opened.0, ALBUM_PLAY);
    answer(&mut opened);
    assert!(shows(&opened.0, FIRST_SONG));
    assert!(plays(&opened, "album-2"));
}

#[test]
fn an_album_plays_when_its_songs_come() {
    let mut opened = open(library(), &empty_copy(), albums_settings());
    click(&mut opened.0, ALBUM);

    click(&mut opened.0, ALBUM_PLAY);
    assert!(!plays(&opened, ALBUM));
    answer(&mut opened);

    assert!(plays(&opened, ALBUM));
}

#[test]
fn an_artist_never_opened_has_the_name_and_the_albums_from_the_first_frame() {
    let copy = copy_of(library(), albums_settings());
    let (mut runtime, ..) = open_held(library(), &copy, albums_settings());

    open_artist(&mut runtime, "artist-5");

    assert!(shows(&runtime, ARTIST_TITLE));
    assert!(shows(&runtime, FIRST_ARTIST_ALBUM));
    assert!(!shows(&runtime, TOP_SONGS));
}

#[test]
fn an_artist_opened_the_last_time_is_whole_from_the_first_frame() {
    let copy = visited(library(), |opened| open_artist(&mut opened.0, "artist-0"));
    let (mut runtime, ..) = open_held(library(), &copy, albums_settings());

    open_artist(&mut runtime, "artist-0");

    assert!(shows(&runtime, FIRST_ARTIST_ALBUM));
    assert!(shows(&runtime, FIRST_TOP_SONG));
    assert!(runtime.find(BIOGRAPHY).is_some());
    let info = kept(&copy).load_songs(None).artists;
    assert!(info.values().any(|artist| {
        artist
            .info
            .as_ref()
            .is_some_and(|info| info.biography.as_deref() == Some(ARTIST_BIOGRAPHY))
    }));
}

#[test]
fn the_albums_of_an_artist_do_not_move_when_the_top_songs_come() {
    let copy = visited(library(), |opened| open_artist(&mut opened.0, "artist-0"));
    let mut opened = open(library(), &copy, albums_settings());
    open_artist(&mut opened.0, "artist-1");
    settle(&mut opened.0);
    let top = |runtime: &Runtime<Shell>| {
        runtime
            .presented(FIRST_ARTIST_ALBUM)
            .map(|(rect, _)| rect[1])
    };
    let before = top(&opened.0);
    assert!(before.is_some());
    assert!(!shows(&opened.0, FIRST_TOP_SONG));

    answer(&mut opened);

    assert!(shows(&opened.0, FIRST_TOP_SONG));
    assert_eq!(top(&opened.0), before);
}

#[test]
fn a_playlist_opened_the_last_time_is_whole_and_in_its_order() {
    let copy = visited(library().with_playlist_covers(), |opened| {
        open_short_playlist(&mut opened.0);
    });
    let connector =
        FakeConnector::with_library(library().with_playlist_covers()).with_copy(Arc::clone(&copy));
    let chosen = connector
        .playlist_sorts
        .save(&short_playlist(), PlaylistSort::NewestFirst);
    assert!(chosen.is_ok());
    let (mut runtime, ..) = open_connector(connector, albums_settings());

    open_short_playlist(&mut runtime);

    assert!(shows(&runtime, FIRST_PLAYLIST_SONG));
    assert_eq!(
        playlist_songs(&runtime),
        [
            "playlist-1-track-2",
            "playlist-1-track-1",
            "playlist-1-track-0"
        ]
    );
}

#[test]
fn a_playlist_is_not_edited_before_the_server_says_what_it_has() {
    let copy = copy_of(library(), albums_settings());
    let mut opened = open_held(library(), &copy, albums_settings());
    let removed = PlaylistChanges {
        removed: vec![0],
        ..PlaylistChanges::default()
    };
    assert!(
        opened
            .2
            .library
            .update_playlist(&short_playlist(), &removed)
            .is_ok()
    );
    open_short_playlist(&mut opened.0);
    let before = playlist_songs(&opened.0);
    assert_eq!(before.len(), 3);

    opened
        .0
        .update(|shell, _| shell.edit_open_playlist(TableEdit::Remove(0)));

    assert_eq!(playlist_songs(&opened.0), before);
    assert_eq!(
        opened
            .0
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(NOT_CONFIRMED_NOTICE)
    );
    answer(&mut opened);
    assert_eq!(playlist_songs(&opened.0), before[1..]);
    opened
        .0
        .update(|shell, _| shell.edit_open_playlist(TableEdit::Remove(0)));
    answer(&mut opened);
    assert_eq!(playlist_songs(&opened.0), before[2..]);
}

#[test]
fn the_menu_of_a_song_does_not_remove_another_one_after_the_playlist_changes() {
    let copy = copy_of(library(), albums_settings());
    let mut opened = open_held(library(), &copy, albums_settings());
    let removed = PlaylistChanges {
        removed: vec![0],
        ..PlaylistChanges::default()
    };
    let changed = opened
        .2
        .library
        .update_playlist(&short_playlist(), &removed);
    assert!(changed.is_ok());
    open_short_playlist(&mut opened.0);
    let before = playlist_songs(&opened.0);
    open_song_menu(&mut opened.0, FIRST_PLAYLIST_SONG);

    answer(&mut opened);
    press(&mut opened.0, Key::Backspace);
    answer(&mut opened);

    assert_eq!(playlist_songs(&opened.0), before[1..]);
    assert_eq!(
        opened
            .0
            .state
            .notice
            .as_ref()
            .map(|notice| notice.message.as_str()),
        Some(PLAYLIST_CHANGED_NOTICE)
    );

    open_song_menu(&mut opened.0, FIRST_PLAYLIST_SONG);
    press(&mut opened.0, Key::Backspace);
    answer(&mut opened);
    assert_eq!(playlist_songs(&opened.0), before[2..]);
}

#[test]
fn a_song_that_kept_its_place_can_be_removed_after_the_playlist_changes() {
    let mut opened = open(library(), &empty_copy(), albums_settings());
    open_short_playlist(&mut opened.0);
    answer(&mut opened);
    let before = playlist_songs(&opened.0);
    opened
        .0
        .update(|shell, _| shell.edit_open_playlist(TableEdit::Remove(2)));
    answer(&mut opened);

    open_song_menu(&mut opened.0, FIRST_PLAYLIST_SONG);
    press(&mut opened.0, Key::Backspace);
    answer(&mut opened);

    assert_eq!(playlist_songs(&opened.0), before[1..2]);
}

#[test]
fn a_favorite_song_and_its_rating_are_kept() {
    let copy = copy_of(listing(), home_settings());
    let mut opened = open(listing(), &copy, albums_settings());
    let track = require_fixture(TrackId::try_from("album-1-track-0").ok());
    let in_copy = || {
        let songs = kept(&copy).load_songs(None).catalog.unwrap_or_default();
        songs
            .iter()
            .find(|song| song.id == track)
            .map(|song| (song.favorite, song.rating))
    };
    assert_eq!(in_copy(), Some((Favorite::Unstarred, Rating::Unrated)));

    opened.0.update(|shell, _| {
        let target = StarTarget::Track(track.clone());
        if let Some(owner) = shell.browser().map(|browser| browser.id) {
            shell.toggle_favorite(owner, &target, Favorite::Unstarred);
            shell.set_rating(owner, target, Rating::Unrated, Rating::Four);
        }
    });
    pump(&mut opened.0, &opened.1);

    assert_eq!(in_copy(), Some((Favorite::Starred, Rating::Four)));
}

#[test]
fn moving_over_the_albums_asks_the_server_for_nothing() {
    let mut opened = open(library(), &empty_copy(), albums_settings());
    let before = opened.1.pending();

    for album in 0..ALBUMS {
        if let Some(([x, y, width, height], _)) = opened.0.presented(&format!("album-{album}")) {
            opened.0.pointer_move(x + width / 2.0, y + height / 2.0);
            opened.0.frame(0.0);
        }
    }

    assert_eq!(opened.1.pending(), before);
}
