use std::collections::HashSet;
use std::sync::Arc;

use loom_domain::{Album, Artist, CoverArtId, Favorite, LibraryItems, PlaybackState, TrackId};
use loom_subsonic::{StarTarget, SubsonicError};

use super::Shell;
use super::library::PageId;
use super::sidebar::LibraryView;
use super::track_table::{TableHeight, TrackTable};
use crate::CoverArea;
use crate::background::{Change, Task};

pub(super) const ALBUM_TILE_PREFIX: &str = "favorite-album";
pub(super) const ARTIST_TILE_PREFIX: &str = "favorite-artist";
const TRACKS_LIST_ID: &str = "favorite-track";
const FAVORITES_TASK: &str = "loom-favorites-load";
const TITLE: &str = "Favorites";
const LOADING_LABEL: &str = "Loading favorites…";
const FAILED_LABEL: &str = "Couldn't load your favorites from the server.";
const EMPTY_LABEL: &str = "Nothing starred yet. Use the heart on an album or song to keep it here.";
const ARTISTS_HEADING: &str = "Artists";
const ALBUMS_HEADING: &str = "Albums";
const SONGS_HEADING: &str = "Songs";
const SUMMARY_SEPARATOR: &str = " · ";
const ARTIST_NOUNS: (&str, &str) = ("artist", "artists");
const ALBUM_NOUNS: (&str, &str) = ("album", "albums");
const SONG_NOUNS: (&str, &str) = ("song", "songs");

#[derive(Default)]
enum FavoritesState {
    #[default]
    Loading,
    Ready {
        artists: Vec<Artist>,
        albums: Vec<Album>,
    },
    Failed,
}

pub(crate) struct FavoritesView {
    tracks: TrackTable,
    state: FavoritesState,
    loading: Option<Task>,
    request: u64,
}

impl FavoritesView {
    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.tracks.set_now_playing(now_playing);
    }

    pub(super) fn new() -> Self {
        Self {
            tracks: TrackTable::new(TRACKS_LIST_ID, TableHeight::Content).with_covers(),
            state: FavoritesState::Loading,
            loading: None,
            request: 0,
        }
    }

    #[cfg(test)]
    pub(super) fn counts(&self) -> Option<(usize, usize, usize)> {
        match &self.state {
            FavoritesState::Ready { artists, albums } => {
                Some((artists.len(), albums.len(), self.tracks.tracks().len()))
            }
            FavoritesState::Loading | FavoritesState::Failed => None,
        }
    }
}

impl Shell {
    pub(super) fn reload_favorites(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let Some(request) = self.browser_owned_mut(owner).map(|browser| {
            let view = &mut browser.favorites;
            view.request = view.request.wrapping_add(1);
            view.request
        }) else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            FAVORITES_TASK,
            move || library.starred(),
            move |shell, result, _| shell.finish_favorites(owner, request, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.favorites.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the favorites");
                let changed = self.browser_owned_mut(owner).is_some_and(|browser| {
                    let view = &mut browser.favorites;
                    view.loading = None;
                    if view.request != request {
                        return false;
                    }
                    if !matches!(view.state, FavoritesState::Ready { .. }) {
                        view.state = FavoritesState::Failed;
                        return true;
                    }
                    false
                });
                if changed {
                    self.sync_favorites_covers();
                }
            }
        }
    }

    fn finish_favorites(
        &mut self,
        owner: PageId,
        request: u64,
        result: Result<LibraryItems, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        if browser.favorites.request != request {
            return Change::Silent;
        }
        browser.favorites.loading = None;
        let LibraryItems {
            mut artists,
            mut albums,
            tracks,
        } = match result {
            Ok(items) => items,
            Err(error) => {
                tracing::warn!(%error, "could not load the favorites");
                if !matches!(browser.favorites.state, FavoritesState::Ready { .. }) {
                    browser.favorites.state = FavoritesState::Failed;
                }
                return Change::Visible;
            }
        };
        for artist in &artists {
            browser
                .annotations
                .reconcile_favorite(&StarTarget::Artist(artist.id.clone()), Favorite::Starred);
        }
        for album in &albums {
            browser
                .annotations
                .reconcile_favorite(&StarTarget::Album(album.id.clone()), Favorite::Starred);
        }
        for track in &tracks {
            browser
                .annotations
                .reconcile_favorite(&StarTarget::Track(track.id.clone()), Favorite::Starred);
        }
        artists.retain(|artist| {
            browser
                .annotations
                .favorite_for(&StarTarget::Artist(artist.id.clone()), Favorite::Starred)
                == Favorite::Starred
        });
        albums.retain(|album| {
            browser
                .annotations
                .favorite_for(&StarTarget::Album(album.id.clone()), Favorite::Starred)
                == Favorite::Starred
        });
        let tracks = tracks
            .into_iter()
            .filter(|track| {
                browser
                    .annotations
                    .favorite_for(&StarTarget::Track(track.id.clone()), Favorite::Starred)
                    == Favorite::Starred
            })
            .collect();
        browser.favorites.tracks.set_tracks(tracks);
        browser.favorites.state = FavoritesState::Ready { artists, albums };
        self.sync_favorites_covers();
        Change::Visible
    }

    pub(super) fn apply_favorite_change(&mut self, target: &StarTarget, favorite: Favorite) {
        if favorite == Favorite::Starred {
            self.reload_favorites();
            return;
        }
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let view = &mut browser.favorites;
        match target {
            StarTarget::Album(id) => {
                if let FavoritesState::Ready { albums, .. } = &mut view.state {
                    albums.retain(|album| album.id != *id);
                }
            }
            StarTarget::Artist(id) => {
                if let FavoritesState::Ready { artists, .. } = &mut view.state {
                    artists.retain(|artist| artist.id != *id);
                }
            }
            StarTarget::Track(id) => {
                let remaining = view
                    .tracks
                    .tracks()
                    .iter()
                    .filter(|track| track.id != *id)
                    .cloned()
                    .collect();
                view.tracks.set_tracks(remaining);
            }
        }
        self.sync_favorites_covers();
    }

    fn sync_favorites_covers(&mut self) {
        let Some((page, albums, artists)) = self.favorites_cover_ids() else {
            return;
        };
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.covers.show(album_area(page), albums);
        browser.covers.show(artist_area(page), artists);
    }

    fn hide_favorites_covers(&mut self) {
        let Some(page) = self
            .browser()
            .and_then(|browser| browser.view_page(LibraryView::Favorites))
            .map(|page| page.id)
        else {
            return;
        };
        let Some(browser) = self.browser_mut() else {
            return;
        };
        browser.covers.hide(album_area(page));
        browser.covers.hide(artist_area(page));
    }

    fn favorites_cover_ids(&self) -> Option<(PageId, HashSet<CoverArtId>, HashSet<CoverArtId>)> {
        let browser = self.browser()?;
        let page = browser.view_page(LibraryView::Favorites)?.id;
        if self.shown_page_id() != Some(page) {
            return None;
        }
        let (albums, artists) = match &browser.favorites.state {
            FavoritesState::Ready { artists, albums } => (
                albums
                    .iter()
                    .filter_map(|album| album.cover_art.clone())
                    .collect(),
                artists
                    .iter()
                    .filter_map(|artist| artist.cover_art.clone())
                    .collect(),
            ),
            FavoritesState::Loading | FavoritesState::Failed => (HashSet::new(), HashSet::new()),
        };
        Some((page, albums, artists))
    }
}

fn album_area(page: PageId) -> CoverArea {
    CoverArea::owned(ALBUM_TILE_PREFIX, page.value())
}

fn artist_area(page: PageId) -> CoverArea {
    CoverArea::owned(ARTIST_TILE_PREFIX, page.value())
}

fn counted(count: usize, nouns: (&str, &str)) -> String {
    let (singular, plural) = nouns;
    let noun = if count == 1 { singular } else { plural };
    format!("{count} {noun}")
}

fn summary(artists: usize, albums: usize, songs: usize) -> String {
    [
        (artists, ARTIST_NOUNS),
        (albums, ALBUM_NOUNS),
        (songs, SONG_NOUNS),
    ]
    .into_iter()
    .filter(|(count, _)| *count > 0)
    .map(|(count, nouns)| counted(count, nouns))
    .collect::<Vec<_>>()
    .join(SUMMARY_SEPARATOR)
}

fn subtitle(view: &FavoritesView) -> String {
    match &view.state {
        FavoritesState::Ready { artists, albums } => {
            summary(artists.len(), albums.len(), view.tracks.tracks().len())
        }
        FavoritesState::Loading | FavoritesState::Failed => String::new(),
    }
}

mod render;
pub(super) use render::render;
#[cfg(test)]
mod tests;
