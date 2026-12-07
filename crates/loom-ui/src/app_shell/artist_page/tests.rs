use std::sync::Arc;

use gpui_kit as gpui;
use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
use loom_domain::{ArtistId, Favorite};
use loom_subsonic::StarTarget;

use super::{ARTIST_HEART_ID, ArtistPage, ArtistSection, ArtistState};
use crate::app_shell::album_tile::OpenArtist;
use crate::app_shell::library::LibraryContent;
use crate::app_shell::test_support::{
    ARTIST_BIOGRAPHY, FakeConnector, FakeLibrary, SIMILAR_ARTIST, click, open_shell, saved_server,
};
use crate::app_shell::{AppShell, Screen};

const ARTIST: &str = "artist-0";

fn open_artist(
    cx: &mut TestAppContext,
    library: FakeLibrary,
) -> Option<(AnyWindowHandle, Entity<AppShell>, Arc<FakeConnector>)> {
    let connector = Arc::new(FakeConnector::with_library(library));
    let server = saved_server().ok()?;
    let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
    cx.run_until_parked();
    let artist = ArtistId::try_from(ARTIST).ok()?;
    cx.update_window(window, |_, window, cx| {
        shell.update(cx, |shell, cx| shell.open_artist(artist, window, cx));
    })
    .ok()?;
    cx.run_until_parked();
    Some((window, shell, connector))
}

fn artist_page(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Entity<ArtistPage>> {
    cx.read(|cx| match &shell.read(cx).screen {
        Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } => browser.artist.as_ref().map(|(page, _)| page.clone()),
        Screen::Library { .. } | Screen::Connect(_) => None,
    })
}

fn sections(shell: &Entity<AppShell>, cx: &TestAppContext) -> Vec<ArtistSection> {
    artist_page(shell, cx).map_or_else(Vec::new, |page| {
        cx.read(|cx| page.read(cx).shown_sections(cx))
    })
}

#[gpui::test]
fn shows_biography_top_songs_albums_and_similar_artists_with_last_fm(cx: &mut TestAppContext) {
    let opened = open_artist(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the artist page opens");
    let Some((_, shell, _)) = opened else { return };

    let biography =
        artist_page(&shell, cx).and_then(|page| cx.read(|cx| page.read(cx).info.biography.clone()));

    assert_eq!(
        sections(&shell, cx),
        [
            ArtistSection::Biography,
            ArtistSection::TopSongs,
            ArtistSection::Albums,
            ArtistSection::SimilarArtists,
        ]
    );
    assert_eq!(biography.as_deref(), Some(ARTIST_BIOGRAPHY));
}

#[gpui::test]
fn shows_only_the_albums_without_last_fm(cx: &mut TestAppContext) {
    let opened = open_artist(cx, FakeLibrary::without_last_fm());
    assert!(opened.is_some(), "the artist page opens");
    let Some((_, shell, _)) = opened else { return };

    assert_eq!(sections(&shell, cx), [ArtistSection::Albums]);
}

#[gpui::test]
fn opening_a_similar_artist_shows_their_page(cx: &mut TestAppContext) {
    let opened = open_artist(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the artist page opens");
    let Some((_, shell, _)) = opened else { return };
    let similar = artist_page(&shell, cx).and_then(|page| {
        cx.read(|cx| {
            page.read(cx)
                .info
                .similar_artists
                .first()
                .map(|artist| artist.id.clone())
        })
        .map(|id| (page, id))
    });
    assert!(similar.is_some(), "the page lists a similar artist");
    let Some((page, similar)) = similar else {
        return;
    };

    cx.update(|cx| page.update(cx, |_, cx| cx.emit(OpenArtist(similar))));
    cx.run_until_parked();
    let shown = artist_page(&shell, cx).map(|page| cx.read(|cx| page.read(cx).id().clone()));

    assert_eq!(
        shown,
        ArtistId::try_from(format!("artist-{SIMILAR_ARTIST}")).ok()
    );
}

fn artist_favorite(shell: &Entity<AppShell>, cx: &TestAppContext) -> Option<Favorite> {
    let page = artist_page(shell, cx)?;
    cx.read(|cx| match &page.read(cx).state {
        ArtistState::Ready(detail) => Some(detail.artist.favorite),
        ArtistState::Loading | ArtistState::Failed => None,
    })
}

fn artist_target() -> Option<StarTarget> {
    ArtistId::try_from(ARTIST).ok().map(StarTarget::Artist)
}

#[gpui::test]
fn the_heart_stars_the_artist_on_the_server(cx: &mut TestAppContext) {
    let opened = open_artist(cx, FakeLibrary::default());
    assert!(opened.is_some(), "the artist page opens");
    let Some((window, shell, connector)) = opened else {
        return;
    };
    assert_eq!(artist_favorite(&shell, cx), Some(Favorite::Unstarred));

    assert!(click(cx, window, ARTIST_HEART_ID).is_some());

    assert_eq!(artist_favorite(&shell, cx), Some(Favorite::Starred));
    assert_eq!(
        connector.library.favorite_changes(),
        artist_target()
            .map(|target| (target, Favorite::Starred))
            .into_iter()
            .collect::<Vec<_>>()
    );
}

#[gpui::test]
fn a_failed_star_rolls_the_artist_heart_back(cx: &mut TestAppContext) {
    let opened = open_artist(cx, FakeLibrary::rejecting_favorites());
    assert!(opened.is_some(), "the artist page opens");
    let Some((window, shell, _)) = opened else {
        return;
    };

    assert!(click(cx, window, ARTIST_HEART_ID).is_some());

    assert_eq!(artist_favorite(&shell, cx), Some(Favorite::Unstarred));
}
