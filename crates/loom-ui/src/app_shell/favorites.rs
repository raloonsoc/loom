use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, ScrollHandle, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use loom_domain::{Album, Artist, Favorite, LibraryItems};
use loom_subsonic::StarTarget;

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::{
    AlbumSubtitle, OpenArtist, render_album_tiles, render_artist_tiles, tile_width,
};
use super::annotation_sync::{AnnotationSync, FavoriteChanged};
use super::cover_cache::CoverCache;
use super::page_section::{render_section, render_status};
use super::player_bar::PlayerBar;
use super::track_table::{RowEditing, TableHeight, TrackTable};
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const ALBUM_TILE_PREFIX: &str = "favorite-album";
const ARTIST_TILE_PREFIX: &str = "favorite-artist";
const TRACKS_LIST_ID: &str = "favorite-track";
const PAGE_ID: &str = "favorites-page";
const TITLE: &str = "Favorites";
const LOADING_LABEL: &str = "Loading favorites…";
const FAILED_LABEL: &str = "Couldn't load your favorites from the server.";
const EMPTY_LABEL: &str = "Nothing starred yet. Use the heart on an album or song to keep it here.";
const ARTISTS_HEADING: &str = "Artists";
const ALBUMS_HEADING: &str = "Albums";
const SONGS_HEADING: &str = "Songs";

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;
const HEADER_GAP: f32 = 4.0;
const SUMMARY_SEPARATOR: &str = " · ";
const ARTIST_NOUNS: (&str, &str) = ("artist", "artists");
const ALBUM_NOUNS: (&str, &str) = ("album", "albums");
const SONG_NOUNS: (&str, &str) = ("song", "songs");
const SECTION_GAP: f32 = 32.0;

enum FavoritesState {
    Loading,
    Ready {
        artists: Vec<Artist>,
        albums: Vec<Album>,
    },
    Failed,
}

pub(super) struct FavoritesView {
    scroll: ScrollHandle,
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    menu: Entity<ActionMenu>,
    tracks: Entity<TrackTable>,
    state: FavoritesState,
    loading: Option<Task<()>>,
    _subscriptions: [Subscription; 4],
}

impl EventEmitter<OpenAlbum> for FavoritesView {}

impl EventEmitter<OpenArtist> for FavoritesView {}

impl FavoritesView {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        favorites: &Entity<AnnotationSync>,
        player: Option<Entity<PlayerBar>>,
        menu: &Entity<ActionMenu>,
        cx: &mut Context<Self>,
    ) -> Self {
        let tracks = cx.new(|cx| {
            TrackTable::new(TRACKS_LIST_ID, TableHeight::Content, player, cx)
                .with_menu(menu.clone(), RowEditing::Locked)
                .with_covers(covers.clone(), cx)
        });
        let subscriptions = [
            cx.observe(&covers, |_, _, cx| cx.notify()),
            cx.observe(&tracks, |_, _, cx| cx.notify()),
            cx.subscribe(&tracks, |_, _, OpenArtist(id), cx| {
                cx.emit(OpenArtist(id.clone()));
            }),
            cx.subscribe(favorites, |view, _, change: &FavoriteChanged, cx| {
                view.apply_favorite(change, cx);
            }),
        ];

        Self {
            scroll: ScrollHandle::new(),
            library,
            covers,
            menu: menu.clone(),
            tracks,
            state: FavoritesState::Loading,
            loading: None,
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |view, cx| {
            let result = cx.background_spawn(async move { library.starred() }).await;
            if view
                .update(cx, |view, cx| view.finish_loading(result, cx))
                .is_err()
            {
                tracing::debug!("the favorites view closed before its items loaded");
            }
        }));
    }

    fn finish_loading(
        &mut self,
        result: Result<LibraryItems, loom_subsonic::SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let LibraryItems {
            artists,
            albums,
            tracks,
        } = match result {
            Ok(items) => items,
            Err(error) => {
                tracing::warn!(%error, "could not load the favorites");
                if !matches!(self.state, FavoritesState::Ready { .. }) {
                    self.state = FavoritesState::Failed;
                }
                cx.notify();
                return;
            }
        };
        self.tracks
            .update(cx, |table, cx| table.set_tracks(tracks, cx));
        self.state = FavoritesState::Ready { artists, albums };
        cx.notify();
    }

    fn apply_favorite(&mut self, change: &FavoriteChanged, cx: &mut Context<Self>) {
        if change.favorite == Favorite::Starred {
            self.reload(cx);
            return;
        }
        match &change.target {
            StarTarget::Album(id) => {
                if let FavoritesState::Ready { albums, .. } = &mut self.state {
                    albums.retain(|album| album.id != *id);
                }
            }
            StarTarget::Artist(id) => {
                if let FavoritesState::Ready { artists, .. } = &mut self.state {
                    artists.retain(|artist| artist.id != *id);
                }
            }
            StarTarget::Track(id) => self.tracks.update(cx, |table, cx| {
                let remaining = table
                    .tracks()
                    .iter()
                    .filter(|track| track.id != *id)
                    .cloned()
                    .collect();
                table.set_tracks(remaining, cx);
            }),
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn counts(&self, cx: &gpui_kit::App) -> Option<(usize, usize, usize)> {
        match &self.state {
            FavoritesState::Ready { artists, albums } => Some((
                artists.len(),
                albums.len(),
                self.tracks.read(cx).tracks().len(),
            )),
            FavoritesState::Loading | FavoritesState::Failed => None,
        }
    }

    fn render_items(&self, width: Pixels, cx: &mut Context<Self>) -> AnyElement {
        let (artists, albums) = match &self.state {
            FavoritesState::Loading => return render_status(LOADING_LABEL, cx),
            FavoritesState::Failed => return render_status(FAILED_LABEL, cx),
            FavoritesState::Ready { artists, albums } => (artists, albums),
        };
        let has_tracks = !self.tracks.read(cx).tracks().is_empty();
        if artists.is_empty() && albums.is_empty() && !has_tracks {
            return render_status(EMPTY_LABEL, cx);
        }
        let mut sections = Vec::new();
        if !artists.is_empty() {
            let tiles = render_artist_tiles(ARTIST_TILE_PREFIX, artists, &self.covers, width, cx);
            sections.push(render_section(ARTISTS_HEADING, tiles));
        }
        if !albums.is_empty() {
            let tiles = render_album_tiles(
                ALBUM_TILE_PREFIX,
                albums,
                AlbumSubtitle::Artist,
                &self.covers,
                Some(&self.menu),
                width,
                cx,
            );
            sections.push(render_section(ALBUMS_HEADING, tiles));
        }
        if has_tracks {
            sections.push(render_section(SONGS_HEADING, self.tracks.clone()));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .children(sections)
            .into_any_element()
    }
}

fn summary(artists: usize, albums: usize, songs: usize) -> String {
    [
        (artists, ARTIST_NOUNS),
        (albums, ALBUM_NOUNS),
        (songs, SONG_NOUNS),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, (singular, plural))| {
        let noun = if count == 1 { singular } else { plural };
        format!("{count} {noun}")
    })
    .collect::<Vec<_>>()
    .join(SUMMARY_SEPARATOR)
}

impl FavoritesView {
    fn subtitle(&self, cx: &gpui_kit::App) -> String {
        match &self.state {
            FavoritesState::Ready { artists, albums } => summary(
                artists.len(),
                albums.len(),
                self.tracks.read(cx).tracks().len(),
            ),
            FavoritesState::Loading | FavoritesState::Failed => String::new(),
        }
    }
}

impl Render for FavoritesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = tile_width(window);
        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .child(TITLE),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .child(self.subtitle(cx)),
                    ),
            )
            .child(self.render_items(width, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    #[test]
    fn summarizes_only_the_kinds_that_have_favorites() {
        assert_eq!(super::summary(1, 2, 0), "1 artist · 2 albums");
        assert_eq!(super::summary(0, 0, 1), "1 song");
    }

    use gpui_kit as gpui;
    use gpui_kit::{AnyWindowHandle, TestAppContext};
    use loom_domain::AlbumId;

    use super::*;
    use crate::app_shell::album_detail::ALBUM_HEART_ID;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, click, open_shell, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};

    const SERVER_STARRED_ALBUM: &str = "album-2";

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
    }

    impl Opened {
        fn counts(&self, cx: &TestAppContext) -> Option<(usize, usize, usize)> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => browser.favorites.read(cx).counts(cx),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn open_favorites(&self, cx: &mut TestAppContext) -> Option<()> {
            click(cx, self.window, LibraryView::Favorites.entry_id())
        }
    }

    fn open_library(cx: &mut TestAppContext, library: FakeLibrary) -> Option<Opened> {
        let connector = Arc::new(FakeConnector::with_library(library));
        let server = saved_server().ok()?;
        let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
        cx.run_until_parked();
        Some(Opened {
            window,
            shell,
            connector,
        })
    }

    #[gpui::test]
    fn lists_the_starred_albums_and_tracks(cx: &mut TestAppContext) {
        let opened = open_library(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };

        assert!(opened.open_favorites(cx).is_some());

        assert_eq!(opened.counts(cx), Some((0, 1, 1)));
    }

    #[gpui::test]
    fn unstarring_an_album_from_its_page_removes_it_from_favorites(cx: &mut TestAppContext) {
        let opened = open_library(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(opened.open_favorites(cx).is_some());
        assert!(click(cx, opened.window, (ALBUM_TILE_PREFIX, 0_usize)).is_some());

        assert!(click(cx, opened.window, ALBUM_HEART_ID).is_some());

        assert_eq!(
            opened.counts(cx),
            Some((0, 0, 1)),
            "the open view drops the album without reloading"
        );
        assert!(opened.open_favorites(cx).is_some());
        assert_eq!(opened.counts(cx), Some((0, 0, 1)));
    }

    #[gpui::test]
    fn an_album_starred_on_the_server_appears_after_reopening(cx: &mut TestAppContext) {
        let opened = open_library(cx, FakeLibrary::default());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(opened.open_favorites(cx).is_some());
        let album = AlbumId::try_from(SERVER_STARRED_ALBUM);
        assert!(album.is_ok(), "the album id is valid");
        let Ok(album) = album else { return };

        opened
            .connector
            .library
            .star_on_server(StarTarget::Album(album));
        assert!(click(cx, opened.window, LibraryView::Albums.entry_id()).is_some());
        assert!(opened.open_favorites(cx).is_some());

        assert_eq!(opened.counts(cx), Some((0, 2, 1)));
    }

    #[gpui::test]
    fn a_rejected_unstar_brings_the_album_back(cx: &mut TestAppContext) {
        let opened = open_library(cx, FakeLibrary::rejecting_favorites());
        assert!(opened.is_some(), "the library opens");
        let Some(opened) = opened else { return };
        assert!(opened.open_favorites(cx).is_some());
        assert!(click(cx, opened.window, (ALBUM_TILE_PREFIX, 0_usize)).is_some());

        assert!(click(cx, opened.window, ALBUM_HEART_ID).is_some());

        assert_eq!(opened.counts(cx), Some((0, 1, 1)));
    }
}
