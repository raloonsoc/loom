use std::sync::Arc;

use loom_domain::{
    Album, ArtistDetail, ArtistId, ArtistInfo, ContrastPreference, CoverArtId, ReleaseType,
    Settings, Track,
};
use rune::{ElementInfo, Env, Runtime};

use super::super::header::{FRAMED_KEY, PLAY_ID, START_MIX_ID, TITLE_ID};
use super::super::sections::{
    ALBUM_TILE_PREFIX, ArtistSection, SINGLE_TILE_PREFIX, TOP_SONGS_TOGGLE_ID,
};
use super::{
    ARTIST, TITLE_BAR_ROOT, artist_settings, browser, open_artist, open_artist_in, page,
    require_fixture, sections, top_songs,
};
use crate::MusicLibrary;
use crate::background::Change;
use crate::background::manual::ManualExecutor;
use crate::fixtures::FakeLibrary;
use crate::shell::Shell;
use crate::shell::test_support::{click, open_library, pump, settle};

const PICTURE: &str = "page-picture";
const TITLE_BAR_BOTTOM: f32 = 52.0;
const TALL_WINDOW: (f32, f32) = (1440.0, 2400.0);
const NARROW_WINDOW: (f32, f32) = (900.0, 2400.0);
const TOP_SONGS: usize = 10;

type Opened = (Runtime<Shell>, Arc<ManualExecutor>);

fn opened(change: impl FnOnce(&mut ArtistDetail)) -> Opened {
    let (mut runtime, executor, connector) = require_fixture(open_artist(FakeLibrary::default()));
    runtime.set_viewport(TALL_WINDOW, Env::default().scale);
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    let mut detail = require_fixture(connector.library.artist(&artist).ok());
    change(&mut detail);
    let owner = require_fixture(browser(&runtime)).id;
    let page = require_fixture(page(&runtime)).id;
    runtime.update(|shell, _| {
        assert_eq!(
            shell.apply_artist_detail(owner, page, &artist, Ok(detail)),
            Change::Visible
        );
    });
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    (runtime, executor)
}

fn albums(kinds: &[(u16, ReleaseType)]) -> Vec<Album> {
    let library = FakeLibrary::default().with_albums_per_artist(kinds.len());
    let artist = require_fixture(ArtistId::try_from(ARTIST).ok());
    let detail = require_fixture(library.artist(&artist).ok());
    detail
        .albums
        .into_iter()
        .zip(kinds)
        .map(|(mut album, (year, kind))| {
            album.year = Some(*year);
            album.metadata.release_types = vec![kind.clone()];
            album
        })
        .collect()
}

fn give_top_songs(runtime: &mut Runtime<Shell>, count: usize) {
    let tracks: Vec<Track> = top_songs().into_iter().cycle().take(count).collect();
    let owner = require_fixture(browser(runtime)).id;
    let page = require_fixture(page(runtime)).id;
    runtime.update(|shell, _| {
        shell.apply_artist_top_songs(owner, page, Ok(tracks));
    });
    settle(runtime);
}

fn found(runtime: &Runtime<Shell>, key: &str) -> Option<ElementInfo> {
    runtime
        .elements()
        .into_iter()
        .find(|element| element.key.as_deref() == Some(key))
}

fn shows(runtime: &Runtime<Shell>, words: &str) -> bool {
    runtime
        .elements()
        .iter()
        .any(|element| element.text.as_deref() == Some(words))
}

fn rect(runtime: &Runtime<Shell>, key: &str) -> [f32; 4] {
    match found(runtime, key) {
        Some(element) => element.rect,
        None => unreachable!("{key} is on the page"),
    }
}

#[test]
fn the_name_leads_the_page_over_the_photo() {
    let (runtime, _) = opened(|_| {});
    let title = rect(&runtime, TITLE_ID);
    let picture = rect(&runtime, PICTURE);
    let play = rect(&runtime, PLAY_ID);
    let mix = rect(&runtime, START_MIX_ID);

    assert!(title[3] > 70.0, "the name is huge: {title:?}");
    assert!(title[1] > TITLE_BAR_BOTTOM, "{title:?}");
    assert!(title[1] + title[3] < play[1], "{title:?} {play:?}");
    assert!(play[1] + play[3] < picture[1] + picture[3]);
    assert!(play[0] < mix[0]);
    assert!(found(&runtime, FRAMED_KEY).is_none());
}

#[test]
fn increased_contrast_keeps_the_photo_beside_the_name() {
    let settings = Settings {
        contrast: ContrastPreference::Increased,
        ..artist_settings()
    };
    let (mut runtime, executor, _) =
        require_fixture(open_library(FakeLibrary::default(), settings));
    open_artist_in(&mut runtime, &executor);
    let photo = rect(&runtime, FRAMED_KEY);
    let title = rect(&runtime, TITLE_ID);
    assert!(photo[0] + photo[2] < title[0], "{photo:?} {title:?}");
    assert!(found(&runtime, PICTURE).is_none());
}

#[test]
fn an_artist_without_a_photo_shows_the_newest_cover() {
    let (runtime, _) = opened(|detail| {
        detail.artist.cover_art = None;
        detail.albums = albums(&[(1971, ReleaseType::Album), (2024, ReleaseType::Single)]);
    });
    assert!(found(&runtime, PICTURE).is_some());
    let covers = &require_fixture(browser(&runtime)).covers;
    let picture = require_fixture(page(&runtime)).picture(covers);
    assert_eq!(picture.map(AsRef::as_ref), Some("cover-1"));
}

#[test]
fn a_photo_the_server_cannot_give_leaves_its_place_to_the_newest_cover() {
    let (mut runtime, executor, _) = require_fixture(open_library(
        FakeLibrary::default().without_cover("artist-cover-0"),
        artist_settings(),
    ));
    open_artist_in(&mut runtime, &executor);
    pump(&mut runtime, &executor);
    settle(&mut runtime);
    let covers = &require_fixture(browser(&runtime)).covers;
    let photo = require_fixture(CoverArtId::try_from("artist-cover-0").ok());
    assert!(covers.is_unavailable(&photo));
    let picture = require_fixture(page(&runtime)).picture(covers);
    assert_eq!(picture.map(AsRef::as_ref), Some("cover-0"));
    assert!(found(&runtime, PICTURE).is_some());
}

#[test]
fn singles_and_eps_have_their_own_section_and_the_newest_go_first() {
    let (runtime, _) = opened(|detail| {
        detail.albums = albums(&[
            (1971, ReleaseType::Album),
            (2020, ReleaseType::Single),
            (2024, ReleaseType::Live),
            (2023, ReleaseType::Ep),
        ]);
    });
    assert_eq!(
        sections(&runtime),
        [
            ArtistSection::TopSongs,
            ArtistSection::Albums,
            ArtistSection::Singles,
            ArtistSection::SimilarArtists,
            ArtistSection::Biography,
        ]
    );
    assert!(shows(&runtime, "2 albums · 2 singles & EPs"));
    let left = |prefix: &str, position: usize| rect(&runtime, &format!("{prefix}-{position}"))[0];
    assert!(left(ALBUM_TILE_PREFIX, 0) < left(ALBUM_TILE_PREFIX, 1));
    let years: Vec<&str> = ["2024", "2023", "2020", "1971"]
        .into_iter()
        .filter(|year| shows(&runtime, year))
        .collect();
    assert_eq!(years, ["2024", "2023", "2020", "1971"]);
    assert!(found(&runtime, &format!("{SINGLE_TILE_PREFIX}-1")).is_some());
    assert!(found(&runtime, &format!("{SINGLE_TILE_PREFIX}-2")).is_none());
}

#[test]
fn an_artist_with_only_singles_shows_no_empty_section() {
    let (runtime, _) = opened(|detail| detail.albums = albums(&[(2024, ReleaseType::Single)]));
    assert!(!sections(&runtime).contains(&ArtistSection::Albums));
    assert!(shows(&runtime, "1 single"));
    assert!(!shows(&runtime, "Albums") || found(&runtime, "artist-section-albums").is_none());
}

#[test]
fn a_couple_of_albums_sit_beside_the_top_songs_when_they_fit() {
    let few = [(2024, ReleaseType::Album), (1971, ReleaseType::Album)];
    let many: Vec<_> = (0..4)
        .map(|year| (2000 + year, ReleaseType::Album))
        .collect();
    for (kinds, window, beside) in [
        (few.as_slice(), TALL_WINDOW, true),
        (few.as_slice(), NARROW_WINDOW, false),
        (many.as_slice(), TALL_WINDOW, false),
    ] {
        let (mut runtime, _) = opened(|detail| detail.albums = albums(kinds));
        runtime.set_viewport(window, Env::default().scale);
        settle(&mut runtime);
        let songs = rect(&runtime, "artist-section-top-songs");
        let shown = rect(&runtime, "artist-section-albums");
        assert_eq!(
            shown[0] > songs[0] + songs[2] && (shown[1] - songs[1]).abs() < 1.0,
            beside,
            "{songs:?} {shown:?}"
        );
        assert!(shown[0] + shown[2] <= window.0, "{shown:?}");
    }
}

#[test]
fn the_top_songs_start_with_five_and_show_the_rest_when_asked() {
    let (mut runtime, _) = opened(|_| {});
    assert!(
        found(&runtime, TOP_SONGS_TOGGLE_ID).is_none(),
        "there is nothing else to show"
    );
    give_top_songs(&mut runtime, TOP_SONGS);
    let row = |index: usize| format!("artist-top-songs-{index}");
    for (label, last) in [("Show all", 4), ("Show less", 9), ("Show all", 4)] {
        assert!(shows(&runtime, label), "{label}");
        assert!(found(&runtime, &row(last)).is_some(), "{label} {last}");
        assert!(found(&runtime, &row(last + 1)).is_none(), "{label} {last}");
        click(&mut runtime, TOP_SONGS_TOGGLE_ID);
        settle(&mut runtime);
    }
}

#[test]
fn the_text_about_the_artist_closes_the_page() {
    let (mut runtime, _) = opened(|_| {});
    let about = rect(&runtime, "artist-section-biography");
    let similar = rect(&runtime, "artist-section-similar-artists");
    assert!(similar[1] + similar[3] <= about[1], "{similar:?} {about:?}");

    let owner = require_fixture(browser(&runtime)).id;
    let (page, artist) = {
        let page = require_fixture(page(&runtime));
        (page.id, page.artist.clone())
    };
    runtime.update(|shell, _| {
        shell.apply_artist_info(owner, page, &artist, Ok(ArtistInfo::default()));
    });
    settle(&mut runtime);
    assert!(found(&runtime, "artist-section-biography").is_none());
}

#[test]
fn the_way_back_from_an_artist_names_the_view() {
    let (mut runtime, _) = opened(|_| {});
    let back = require_fixture(found(&runtime, TITLE_BAR_ROOT));
    assert_eq!(back.label.as_deref(), Some("Back to Albums"));
    click(&mut runtime, TITLE_BAR_ROOT);
    settle(&mut runtime);
    assert!(page(&runtime).is_none());
}
