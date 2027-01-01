use std::collections::HashSet;
use std::sync::Arc;

use loom_domain::{AlbumCopy, AlbumDetail, ArtistDetail, ArtistId, CoverArtId};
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
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let Browser {
            album,
            annotations,
            known,
            ..
        } = browser;
        let Some(album_page) = album.as_mut().filter(|album| album.id == page) else {
            return Change::Silent;
        };
        album_page.loading = None;
        let wanted = album_page.wanted.take();
        let detail = match result {
            Ok(detail) => detail,
            Err(error) => {
                tracing::warn!(%error, "could not load the album");
                album_page.show_album(AlbumState::Failed);
                self.sync_album_covers(owner, page);
                return Change::Visible;
            }
        };
        let artist = detail.album.artists.primary_id().cloned();
        let mut change = annotations.reconcile_detail(&detail);
        if !album_page.shows(&detail) {
            let answered = AlbumCopy::from(&detail);
            known.keep_album(answered.clone());
            album_page.show_album(AlbumState::Ready(Box::new(LoadedAlbum::from(detail))));
            change = Change::Visible;
            self.keep(owner, move |kept| kept.keep_album(&answered));
        }
        let photo_known = self.show_known_photo(owner, page);
        self.sync_album_covers(owner, page);
        if let Some(artist) = artist.filter(|_| !photo_known) {
            self.start_album_artist_load(owner, page, artist);
        }
        if let Some(playing) = wanted {
            self.play_open_album(owner, page, playing);
            change = Change::Visible;
        }
        change
    }

    fn show_known_photo(&mut self, owner: PageId, page: PageId) -> bool {
        let photo = self.browser_owned(owner).and_then(|browser| {
            let album = browser.album.as_ref().filter(|album| album.id == page)?;
            let artist = album.loaded()?.album.artists.primary_id()?;
            browser.known_photo(artist).cloned()
        });
        let known = photo.is_some();
        if let Some(AlbumState::Ready(loaded)) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.album.as_mut())
            .filter(|_| known)
            .map(|album| &mut album.state)
        {
            loaded.artist_cover = photo;
        }
        known
    }

    pub(in crate::shell) fn show_known_album(&mut self, owner: PageId) -> Change {
        let Some((page, known)) = self.browser_owned(owner).and_then(|browser| {
            let page = browser.album.as_ref().filter(|page| !page.has_songs())?;
            let known = browser.known_album(&page.album)?;
            let news = known.tracks.is_some() || matches!(page.state, AlbumState::Loading);
            news.then_some((page.id, known))
        }) else {
            return Change::Silent;
        };
        let wanted = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.album.as_mut())
            .and_then(|album| {
                album.show_album(AlbumState::Ready(Box::new(LoadedAlbum::from(known))));
                if album.has_songs() {
                    album.wanted.take()
                } else {
                    None
                }
            });
        self.show_known_photo(owner, page);
        self.sync_album_covers(owner, page);
        if let Some(playing) = wanted {
            self.play_open_album(owner, page, playing);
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
            if loaded.artist_cover == cover {
                return Change::Silent;
            }
            loaded.artist_cover = cover;
        }
        self.sync_album_covers(owner, page);
        Change::Visible
    }
}
