use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

use loom_domain::{
    AccentColor, AlbumId, ArtistId, ContrastPreference, CoverArtId, Hue, PlaybackEvent,
    PlaybackState, PlaylistId, Settings, StartView, Theme, WindowMaterial,
};
use rune::{ImageCache, Runtime};

use super::canvas::{COLOR_CHANGE, LAYER_PREFIX, WASH_TASK};
use super::{Origin, PHOTO_COLORS_TASK, Source, Themes};
use crate::background::manual::ManualExecutor;
use crate::cover_cache::COLORS_TASK;
use crate::fixtures::{FakeConnector, FakeLibrary};
use crate::shell::Shell;
use crate::shell::player_bar::{EVENT_POLL_INTERVAL, SHEET_SLIDE};
use crate::shell::sidebar::{LibraryView, SIDEBAR_ID};
use crate::shell::test_support::{
    albums_settings, border_color, open_library, pump, require_fixture, settle,
};
use crate::theme::{Appearance, ContrastLevel, LIGHT, TRANSPARENT, Tint};
use crate::{ActiveTheme, Rgba, extract_colors, window_material::WINDOW_TINT_KEY};

type Opened = (Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>);

const FIRST_ALBUM: &str = "album-0";
const SECOND_ALBUM: &str = "album-1";
const SONG_COVER: &str = "cover-0";
const ARTIST: &str = "artist-0";
const PLAYLIST: &str = "playlist-0";
const PNG_PHOTO: &[u8] = include_bytes!("../../../tests/fixtures/cover_colors/alpha.png");

fn library() -> FakeLibrary {
    FakeLibrary::default().with_full_size_covers()
}

fn open(settings: Settings) -> Opened {
    require_fixture(open_library(library(), settings))
}

fn themes(runtime: &Runtime<Shell>) -> Themes {
    require_fixture(runtime.state.ambience.themes())
}

fn ground(runtime: &Runtime<Shell>) -> Rgba {
    themes(runtime).window.palette.page_background
}

fn washed(runtime: &Runtime<Shell>) -> bool {
    runtime.state.ambience.canvas.washed()
}

fn rest(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    pump(runtime, executor);
    settle(runtime);
    executor.advance(COLOR_CHANGE);
    pump(runtime, executor);
    settle(runtime);
}

fn open_album(runtime: &mut Runtime<Shell>, album: &str) {
    let album = require_fixture(AlbumId::try_from(album).ok());
    runtime.update(|shell, _| shell.open_album(album));
}

fn open_playlist(runtime: &mut Runtime<Shell>) {
    let playlist = require_fixture(PlaylistId::try_from(PLAYLIST).ok());
    runtime.update(|shell, tx| shell.open_playlist(playlist, tx));
}

fn show_albums(runtime: &mut Runtime<Shell>) {
    runtime.update(|shell, tx| shell.show_view(LibraryView::Albums, tx));
}

fn play(runtime: &mut Runtime<Shell>, executor: &ManualExecutor, connector: &FakeConnector) {
    let album = require_fixture(AlbumId::try_from(FIRST_ALBUM).ok());
    let cover = require_fixture(CoverArtId::try_from(SONG_COVER).ok());
    let mut tracks = require_fixture(FakeLibrary::tracks(&album).ok());
    for track in &mut tracks {
        track.cover_art = Some(cover.clone());
    }
    let track = require_fixture(tracks.first()).id.clone();
    runtime.update(move |shell, _| shell.play_tracks(tracks, 0));
    connector.emit(PlaybackEvent::TrackStarted(track));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Playing));
    executor.advance(EVENT_POLL_INTERVAL);
    rest(runtime, executor);
}

#[test]
fn nothing_playing_keeps_the_usual_window() {
    let (mut runtime, executor, _) = open(albums_settings());
    rest(&mut runtime, &executor);
    assert_eq!(themes(&runtime).window.palette, LIGHT);
    assert_eq!(themes(&runtime).page.palette, LIGHT);
    assert!(!washed(&runtime));
}

#[test]
fn an_album_and_an_artist_give_the_whole_window_one_color() {
    let (mut runtime, executor, _) = open(albums_settings());
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    let album = themes(&runtime);
    assert_ne!(album.window.palette.page_background, LIGHT.page_background);
    assert_ne!(album.page.palette.playing_accent, LIGHT.playing_accent);
    assert_eq!(album.window.palette.playing_accent, LIGHT.playing_accent);
    assert_eq!(album.window.palette.sidebar_background, TRANSPARENT);
    assert_eq!(album.window.palette.page_surface, TRANSPARENT);
    assert_eq!(
        album.window.palette.page_ground(),
        album.window.palette.page_background
    );
    assert!(!washed(&runtime));

    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    rest(&mut runtime, &executor);
    assert_ne!(ground(&runtime), LIGHT.page_background);
    assert!(!washed(&runtime));
}

#[test]
fn a_playlist_and_the_song_that_plays_make_the_window_glow() {
    let (mut runtime, executor, connector) = open(albums_settings());
    open_playlist(&mut runtime);
    rest(&mut runtime, &executor);
    assert_ne!(ground(&runtime), LIGHT.page_background);
    assert!(washed(&runtime));

    show_albums(&mut runtime);
    rest(&mut runtime, &executor);
    assert_eq!(ground(&runtime), LIGHT.page_background);
    assert!(!washed(&runtime));

    play(&mut runtime, &executor, &connector);
    assert_ne!(ground(&runtime), LIGHT.page_background);
    assert_eq!(
        themes(&runtime).page.palette.playing_accent,
        LIGHT.playing_accent
    );
    assert!(washed(&runtime));
}

#[test]
fn listen_now_glows_with_the_featured_album_until_a_song_plays() {
    let (mut runtime, executor, connector) = open(Settings {
        start_view: StartView::Home,
        ..albums_settings()
    });
    rest(&mut runtime, &executor);
    let featured = ground(&runtime);
    assert_ne!(featured, LIGHT.page_background);
    assert!(washed(&runtime));

    play(&mut runtime, &executor, &connector);
    let song = themes(&runtime).window;
    show_albums(&mut runtime);
    rest(&mut runtime, &executor);
    assert_eq!(themes(&runtime).window, song);
}

#[test]
fn another_featured_album_changes_the_glow_of_listen_now() {
    let library = FakeLibrary::with_albums(40).with_full_size_covers();
    let settings = Settings {
        start_view: StartView::Home,
        ..albums_settings()
    };
    let (mut runtime, executor, _) = require_fixture(open_library(library, settings));
    rest(&mut runtime, &executor);
    let before = ground(&runtime);
    runtime.update(|shell, _| shell.reload_home_at(UNIX_EPOCH + Duration::from_hours(24)));
    rest(&mut runtime, &executor);
    rest(&mut runtime, &executor);
    assert!(washed(&runtime));
    assert_ne!(ground(&runtime), before);
}

#[test]
fn the_photo_of_a_playlist_gives_its_colors() {
    let (mut runtime, executor, _) = open(albums_settings());
    open_playlist(&mut runtime);
    rest(&mut runtime, &executor);
    let before = ground(&runtime);
    let playlist = require_fixture(PlaylistId::try_from(PLAYLIST).ok());
    runtime.update(|shell, _| {
        if let Some(covers) = &mut shell.custom_covers {
            covers.apply(playlist, PNG_PHOTO.to_vec());
        }
    });
    rest(&mut runtime, &executor);
    assert!(!executor.pending_named(PHOTO_COLORS_TASK));
    assert_ne!(ground(&runtime), before);
}

#[test]
fn going_fast_through_albums_leaves_the_colors_of_the_last_one() {
    let (mut expected, waited, _) = open(albums_settings());
    open_album(&mut expected, SECOND_ALBUM);
    rest(&mut expected, &waited);

    let (mut runtime, executor, _) = open(albums_settings());
    executor.hold(COLORS_TASK);
    for album in [FIRST_ALBUM, SECOND_ALBUM] {
        open_album(&mut runtime, album);
        pump(&mut runtime, &executor);
        assert_eq!(ground(&runtime), LIGHT.page_background);
    }
    executor.release();
    rest(&mut runtime, &executor);
    assert_eq!(themes(&runtime), themes(&expected));
}

#[test]
fn leaving_a_page_while_its_glows_are_prepared_never_shows_them() {
    let (mut runtime, executor, _) = open(albums_settings());
    executor.hold(WASH_TASK);
    open_playlist(&mut runtime);
    pump(&mut runtime, &executor);
    assert!(executor.pending_named(WASH_TASK));
    show_albums(&mut runtime);
    pump(&mut runtime, &executor);
    executor.release();
    rest(&mut runtime, &executor);
    assert!(!washed(&runtime));
    assert_eq!(ground(&runtime), LIGHT.page_background);
}

#[test]
fn an_album_whose_colors_cannot_be_read_keeps_the_usual_window() {
    let (mut runtime, executor, _) = open(albums_settings());
    executor.refuse(COLORS_TASK);
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    assert_eq!(themes(&runtime).page.palette, LIGHT);
}

#[test]
fn the_accent_the_listener_chose_stays_over_the_cover() {
    let chosen = Settings {
        accent: AccentColor::Swatch(Hue::Purple),
        ..albums_settings()
    };
    let (mut runtime, executor, _) = open(chosen);
    rest(&mut runtime, &executor);
    let before = themes(&runtime).page.palette.playing_accent;
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    assert_ne!(ground(&runtime), LIGHT.page_background);
    assert_eq!(themes(&runtime).page.palette.playing_accent, before);
}

#[test]
fn increased_contrast_keeps_solid_backgrounds_and_lines() {
    let (mut runtime, executor, connector) = open(albums_settings());
    play(&mut runtime, &executor, &connector);
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    assert_eq!(
        border_color(&runtime, SIDEBAR_ID),
        Some(LIGHT.glass_edge.into())
    );
    runtime.update(|shell, _| shell.settings.contrast = ContrastPreference::Increased);
    rest(&mut runtime, &executor);
    let palette = themes(&runtime).window.palette;
    assert_eq!(palette.page_background, LIGHT.page_background);
    assert_ne!(palette.page_surface, TRANSPARENT);
    assert_eq!(
        border_color(&runtime, SIDEBAR_ID),
        Some(palette.glass_edge.into())
    );
    assert_eq!(palette.glass_edge, palette.chrome_line);
    assert_ne!(palette.chrome_line, TRANSPARENT);
}

#[test]
fn the_window_rests_while_the_song_plays_and_when_it_is_paused() {
    let (mut runtime, executor, connector) = open(albums_settings());
    play(&mut runtime, &executor, &connector);
    assert!(washed(&runtime));
    connector.emit(PlaybackEvent::StateChanged(PlaybackState::Paused));
    executor.advance(EVENT_POLL_INTERVAL);
    rest(&mut runtime, &executor);
    assert!(!runtime.animating());
    assert!(!executor.pending_named(WASH_TASK));
    assert!(!runtime.state.ambience.canvas.changing());
}

#[test]
fn going_back_to_a_song_already_seen_prepares_nothing() {
    let (mut runtime, executor, connector) = open(albums_settings());
    play(&mut runtime, &executor, &connector);
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    executor.hold(WASH_TASK);
    show_albums(&mut runtime);
    rest(&mut runtime, &executor);
    assert!(!executor.pending_named(WASH_TASK));
    assert!(washed(&runtime));
}

#[test]
fn another_theme_changes_the_colors_at_once() {
    let (mut runtime, executor, _) = open(albums_settings());
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    runtime.update(|shell, _| shell.settings.theme = Theme::Dark);
    runtime.frame(0.0);
    assert!(!runtime.state.ambience.canvas.changing());
}

#[test]
fn a_translucent_window_keeps_its_glass_under_the_color() {
    let glass = Settings {
        window_material: WindowMaterial::Glass,
        ..albums_settings()
    };
    let (mut runtime, executor, connector) = open(glass);
    rest(&mut runtime, &executor);
    let before = ground(&runtime);
    open_album(&mut runtime, FIRST_ALBUM);
    rest(&mut runtime, &executor);
    let after = ground(&runtime);
    assert_ne!(after, before);
    assert!((after.a - before.a).abs() < f32::EPSILON);
    assert!(runtime.presented(WINDOW_TINT_KEY).is_some());
    show_albums(&mut runtime);
    play(&mut runtime, &executor, &connector);
    assert!(washed(&runtime));
    assert!(runtime.presented(WINDOW_TINT_KEY).is_none());
}

#[test]
fn now_playing_hides_the_glows_it_covers() {
    let (mut runtime, executor, connector) = open(albums_settings());
    play(&mut runtime, &executor, &connector);
    let glows = |runtime: &Runtime<Shell>| {
        runtime.elements().iter().any(|element| {
            element
                .key
                .as_deref()
                .is_some_and(|key| key.starts_with(LAYER_PREFIX))
        })
    };
    assert!(glows(&runtime));
    runtime.set_wall_time(UNIX_EPOCH);
    runtime.update(|shell, tx| shell.open_sheet_at(tx.wall_time()));
    runtime.frame(0.0);
    assert!(glows(&runtime));
    runtime.set_wall_time(UNIX_EPOCH + SHEET_SLIDE);
    rest(&mut runtime, &executor);
    assert!(!glows(&runtime));
}

#[test]
fn a_dark_window_under_an_orange_cover_takes_its_red_and_a_light_one_its_orange() {
    const ORANGE: [u8; 4] = [236, 152, 84, 255];
    const CORAL: [u8; 4] = [233, 87, 72, 255];
    let images = ImageCache::new(Arc::new(|| {}));
    let picture = images.rgba(3, 1, [ORANGE, ORANGE, CORAL].concat());
    require_fixture(picture.wait().ok());
    let source = Source {
        tones: require_fixture(extract_colors(&picture)).tones(),
        tint: Tint::Even,
        origin: Origin::Page,
    };
    for (appearance, place) in [(Appearance::Dark, 1), (Appearance::Light, 0)] {
        let plain = ActiveTheme::new(
            appearance,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            ContrastLevel::Standard,
        );
        let color = source.tones.all[place];
        assert_eq!(
            super::themes(&plain, Some(&source)).window,
            plain.tinted(&[color], Tint::Even),
            "{appearance:?}"
        );
    }
}
