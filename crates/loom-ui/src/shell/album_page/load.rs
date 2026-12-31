use std::collections::HashSet;
use std::sync::Arc;

use loom_domain::{AlbumDetail, ArtistDetail, ArtistId, CoverArtId};
use loom_subsonic::SubsonicError;

use super::{AlbumState, LoadedAlbum};
use crate::background::Change;
use crate::shell::Shell;
use crate::shell::library::{Browser, PageId};

pub(in crate::shell) const ALBUM_DETAIL_TASK: &str = "loom-album-detail";
pub(in crate::shell) const ALBUM_ARTIST_TASK: &str = "loom-album-artist";

impl super::AlbumPage {
    fn large_cover(&self) -> Option<CoverArtId> {
        match &self.state {
            AlbumState::Ready(album) => album.cover_art.clone(),
            AlbumState::Loading | AlbumState::Failed => None,
        }
    }

    fn cover_ids(&self) -> HashSet<CoverArtId> {
        match &self.state {
            AlbumState::Ready(album) => [album.cover_art.clone(), album.artist_cover.clone()]
                .into_iter()
                .flatten()
                .collect(),
            AlbumState::Loading | AlbumState::Failed => HashSet::new(),
        }
    }
}

impl Shell {
    pub(in crate::shell) fn start_album_detail_load(&mut self, owner: PageId, page: PageId) {
        let Some((library, album)) = self.browser_owned(owner).and_then(|browser| {
            let album = browser.album.as_ref().filter(|album| album.id == page)?;
            Some((Arc::clone(&browser.library), album.album.clone()))
        }) else {
            return;
        };
        if let Some(album) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.album.as_mut())
            .filter(|album| album.id == page)
        {
            album.loading = None;
            album.artist_loading = None;
        }
        let result = self.background.run(
            ALBUM_DETAIL_TASK,
            move || library.album(&album),
            move |shell, result, _| shell.apply_album_detail(owner, page, result),
        );
        match result {
            Ok(task) => {
                if let Some(album) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.album.as_mut())
                    .filter(|album| album.id == page)
                {
                    album.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the album");
                if let Some(album) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.album.as_mut())
                    .filter(|album| album.id == page)
                {
                    album.show_album(AlbumState::Failed);
                }
            }
        }
    }

    pub(in crate::shell) fn reload_album_detail(&mut self, owner: PageId, page: PageId) {
        self.start_album_detail_load(owner, page);
    }

    pub(crate) fn apply_album_detail(
        &mut self,
        owner: PageId,
        page: PageId,
        result: Result<AlbumDetail, SubsonicError>,
    ) -> Change {
        let artist = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            let Browser {
                album, annotations, ..
            } = browser;
            let Some(album_page) = album.as_mut().filter(|album| album.id == page) else {
                return Change::Silent;
            };
            album_page.loading = None;
            match result {
                Ok(detail) => {
                    let artist = detail.album.artists.primary_id().cloned();
                    annotations.reconcile_detail(&detail);
                    album_page.show_album(AlbumState::Ready(Box::new(LoadedAlbum::from(detail))));
                    artist
                }
                Err(error) => {
                    tracing::warn!(%error, "could not load the album");
                    album_page.show_album(AlbumState::Failed);
                    None
                }
            }
        };
        self.sync_album_covers(owner, page);
        if let Some(artist) = artist {
            self.start_album_artist_load(owner, page, artist);
        }
        Change::Visible
    }

    pub(in crate::shell) fn sync_album_covers(&mut self, owner: PageId, page: PageId) {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        let (area, ids, large) = {
            let Some(album) = browser.album.as_ref().filter(|album| album.id == page) else {
                return;
            };
            (album.cover_area, album.cover_ids(), album.large_cover())
        };
        if ids.is_empty() {
            browser.covers.hide(area);
        } else {
            browser.covers.show_with_large(area, ids, large.as_ref());
        }
    }

    fn start_album_artist_load(&mut self, owner: PageId, page: PageId, artist: ArtistId) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let result = self.background.run(
            ALBUM_ARTIST_TASK,
            move || library.artist(&artist),
            move |shell, result, _| shell.apply_album_artist_cover(owner, page, result),
        );
        match result {
            Ok(task) => {
                if let Some(album) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.album.as_mut())
                    .filter(|album| album.id == page)
                {
                    album.artist_loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the album's artist");
            }
        }
    }

    pub(crate) fn apply_album_artist_cover(
        &mut self,
        owner: PageId,
        page: PageId,
        result: Result<ArtistDetail, SubsonicError>,
    ) -> Change {
        {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            let Browser { album, .. } = browser;
            let Some(album_page) = album.as_mut().filter(|album| album.id == page) else {
                return Change::Silent;
            };
            album_page.artist_loading = None;
            let cover = match result {
                Ok(detail) => detail.artist.cover_art,
                Err(error) => {
                    tracing::warn!(%error, "could not load the album's artist");
                    return Change::Silent;
                }
            };
            let AlbumState::Ready(loaded) = &mut album_page.state else {
                return Change::Silent;
            };
            loaded.artist_cover = cover;
        }
        self.sync_album_covers(owner, page);
        Change::Visible
    }
}
