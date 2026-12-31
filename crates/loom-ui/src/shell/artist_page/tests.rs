use std::sync::Arc;

use loom_audio::Command;
use loom_domain::{
    ArtistId, CreditedArtist, Favorite, Settings, StartView, Theme, Track, WindowMaterial,
};
use loom_subsonic::{SongCount, StarTarget};
use rune::Runtime;

use super::header::{ARTIST_HEART_ID, START_MIX_ID};
use super::load::TOP_SONG_COUNT;
use super::sections::{ALBUM_TILE_PREFIX, ArtistSection, SIMILAR_TILE_PREFIX};
use super::{ArtistPage, ArtistState, TOP_SONGS_LIST_ID};
use crate::MusicLibrary;
use crate::background::manual::ManualExecutor;
use crate::fixtures::{
    ARTIST_BIOGRAPHY, FakeConnector, FakeLibrary, MIX_ARTIST_PREFIX, MIX_SONGS, SIMILAR_ARTIST,
};
use crate::shell::test_support::{click, open_library, pump, require_fixture, settle};
use crate::shell::{Browser, LibraryView, PageId, Shell};

mod hero;
mod large_portrait;
mod loading;
mod playing;
mod review;

const ARTIST: &str = "artist-0";
const SECOND_ARTIST: &str = "artist-1";
const MISSING_ARTIST: &str = "artist-2";
const TALL_VIEWPORT: (f32, f32) = (1280.0, 1600.0);
const TITLE_BAR_ROOT: &str = "title-bar-root";

fn artist_settings() -> Settings {
    Settings {
        start_view: StartView::Albums,
        theme: Theme::Light,
        window_material: WindowMaterial::Opaque,
        ..Settings::default()
    }
}

fn open_artist(
    library: FakeLibrary,
) -> Option<(Runtime<Shell>, Arc<ManualExecutor>, Arc<FakeConnector>)> {
    let (mut runtime, executor, connector) = open_library(library, artist_settings())?;
    open_artist_in(&mut runtime, &executor);
    Some((runtime, executor, connector))
}

fn open_artist_in(runtime: &mut Runtime<Shell>, executor: &ManualExecutor) {
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    runtime.update(|shell, _| shell.open_artist(artist));
    pump(runtime, executor);
    settle(runtime);
}

fn browser(runtime: &Runtime<Shell>) -> Option<&Browser> {
    runtime.state.browser()
}

fn page(runtime: &Runtime<Shell>) -> Option<&ArtistPage> {
    browser(runtime)?.artist.as_ref()
}

fn sections(runtime: &Runtime<Shell>) -> Vec<ArtistSection> {
    page(runtime).map_or_else(Vec::new, ArtistPage::shown_sections)
}

fn artist_page_id(runtime: &Runtime<Shell>) -> Option<PageId> {
    page(runtime).map(|page| page.id)
}

fn artist_favorite(runtime: &Runtime<Shell>) -> Option<Favorite> {
    let page = page(runtime)?;
    let ArtistState::Ready(detail) = &page.state else {
        return None;
    };
    let target = StarTarget::Artist(detail.artist.id.clone());
    Some(runtime.state.favorite_for(&target, detail.artist.favorite))
}

fn top_songs() -> Vec<Track> {
    let library = FakeLibrary::default();
    let count = require_fixture(SongCount::new(TOP_SONG_COUNT).ok());
    require_fixture(library.top_songs("Artist 0", count).ok())
}

fn credited_artists() -> Vec<CreditedArtist> {
    [SECOND_ARTIST, MISSING_ARTIST, "artist-3"]
        .into_iter()
        .enumerate()
        .map(|(index, id)| CreditedArtist {
            id: ArtistId::try_from(id).ok(),
            name: format!("Artist {}", index + 1),
        })
        .collect()
}

#[test]
fn shows_top_songs_albums_similar_artists_and_the_biography_with_last_fm() {
    let Some((runtime, _executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(
        sections(&runtime),
        [
            ArtistSection::TopSongs,
            ArtistSection::Albums,
            ArtistSection::SimilarArtists,
            ArtistSection::Biography,
        ]
    );
    let biography = page(&runtime).and_then(|page| page.info.biography.clone());
    assert_eq!(biography.as_deref(), Some(ARTIST_BIOGRAPHY));
    for key in [
        "artist-section-biography",
        "artist-section-top-songs",
        "artist-section-albums",
        "artist-section-similar-artists",
    ] {
        assert!(runtime.find(key).is_some(), "{key} is shown");
    }
}

#[test]
fn shows_only_the_albums_without_last_fm() {
    let Some((runtime, _executor, _connector)) = open_artist(FakeLibrary::without_last_fm()) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(sections(&runtime), [ArtistSection::Albums]);
    for key in [
        "artist-section-biography",
        "artist-section-top-songs",
        "artist-section-similar-artists",
    ] {
        assert!(runtime.find(key).is_none(), "{key} is absent");
    }
    assert!(runtime.find("artist-section-albums").is_some());
}

#[test]
fn opening_a_similar_artist_shows_their_page() {
    let Some((mut runtime, executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport(TALL_VIEWPORT, 1.0);
    settle(&mut runtime);
    let similar = page(&runtime).and_then(|page| {
        page.info
            .similar_artists
            .first()
            .map(|artist| artist.id.clone())
    });
    assert!(similar.is_some(), "the page lists a similar artist");
    let Some(similar) = similar else {
        return;
    };

    click(&mut runtime, &format!("{SIMILAR_TILE_PREFIX}-0"));
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        page(&runtime).map(|page| page.artist.clone()),
        Some(similar.clone())
    );
    assert_eq!(
        similar,
        require_fixture(ArtistId::try_from(format!("artist-{SIMILAR_ARTIST}")).ok())
    );
    assert_eq!(
        page(&runtime).map(|page| page.title.as_deref()),
        Some(Some("Artist 1"))
    );
}

#[test]
fn clicking_an_album_tile_opens_the_album() {
    let Some((mut runtime, _executor, _connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    runtime.set_viewport(TALL_VIEWPORT, 1.0);
    settle(&mut runtime);
    click(&mut runtime, &format!("{ALBUM_TILE_PREFIX}-0"));
    settle(&mut runtime);
    let opened = browser(&runtime).and_then(|browser| browser.album.as_ref());
    assert!(opened.is_some(), "the album page opens");
    assert_eq!(opened.map(|album| album.album.as_ref()), Some("album-0"));
}

#[test]
fn the_heart_stars_the_artist_on_the_server() {
    let Some((mut runtime, executor, connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(artist_favorite(&runtime), Some(Favorite::Unstarred));

    click(&mut runtime, ARTIST_HEART_ID);
    pump(&mut runtime, &executor);

    assert_eq!(artist_favorite(&runtime), Some(Favorite::Starred));
    let target = ArtistId::try_from(ARTIST).ok().map(StarTarget::Artist);
    assert_eq!(
        connector.library.favorite_changes(),
        target
            .map(|target| (target, Favorite::Starred))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[test]
fn a_failed_star_rolls_the_artist_heart_back() {
    let Some((mut runtime, executor, _connector)) = open_artist(FakeLibrary::rejecting_favorites())
    else {
        unreachable!("the test setup is available");
    };

    click(&mut runtime, ARTIST_HEART_ID);
    pump(&mut runtime, &executor);

    assert_eq!(artist_favorite(&runtime), Some(Favorite::Unstarred));
}

#[test]
fn each_credited_artist_opens_their_own_page() {
    let credited = credited_artists();
    for (position, artist) in credited.iter().enumerate() {
        let Some((mut runtime, executor, connector)) = open_artist(
            FakeLibrary::with_top_song_artists(credited.clone()).with_albums_per_artist(3),
        ) else {
            unreachable!("the test setup is available");
        };
        let expected = require_fixture(artist.id.clone());
        let link = format!("{TOP_SONGS_LIST_ID}-artist-0-{position}");
        assert!(runtime.try_click(&link).is_ok(), "{link} is clickable");
        runtime.frame(0.0);
        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert_eq!(
            page(&runtime).map(|page| page.artist.clone()),
            Some(expected)
        );
        assert!(
            connector.player.commands().is_empty(),
            "the artist link does not play the track row underneath"
        );
    }
}

#[test]
fn a_page_without_biography_similar_artists_or_top_songs_skips_those_sections() {
    let Some((runtime, _executor, _connector)) = open_artist(FakeLibrary::without_last_fm()) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(sections(&runtime), [ArtistSection::Albums]);
    for key in [
        "artist-section-biography",
        "artist-section-top-songs",
        "artist-section-similar-artists",
    ] {
        assert!(runtime.find(key).is_none(), "{key} is not drawn");
    }
}

#[test]
fn the_mix_button_starts_an_artist_mix() {
    let Some((mut runtime, executor, connector)) = open_artist(FakeLibrary::default()) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, START_MIX_ID);
    pump(&mut runtime, &executor);

    let queued = connector
        .player
        .commands()
        .into_iter()
        .rev()
        .find_map(|command| match command {
            Command::Play(queue) => Some(queue),
            _ => None,
        });
    let Some(queue) = queued else {
        unreachable!("the mix button starts playback");
    };
    let tracks: Vec<_> = queue
        .current()
        .into_iter()
        .chain(queue.upcoming())
        .collect();
    assert_eq!(tracks.len(), MIX_SONGS);
    assert!(tracks.iter().all(|track| {
        track
            .artists
            .display
            .as_deref()
            .is_some_and(|artist| artist.starts_with(MIX_ARTIST_PREFIX))
    }));
}

#[test]
fn opening_an_artist_from_the_grid_shows_the_artist_root() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), artist_settings())
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, LibraryView::Artists.entry_id());
    settle(&mut runtime);
    click(&mut runtime, "artist-tile-0");
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let breadcrumb = require_fixture(runtime.state.breadcrumb());
    assert_eq!(breadcrumb.root, "Artists");
    assert_eq!(breadcrumb.leaf.as_deref(), Some("Artist 0"));
    click(&mut runtime, TITLE_BAR_ROOT);
    settle(&mut runtime);
    assert!(page(&runtime).is_none());
}
