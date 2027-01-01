use std::sync::Arc;

use loom_domain::{ArtistDetail, ArtistId, ArtistInfo, Track};
use loom_subsonic::{SongCount, StarTarget, SubsonicError};

use super::{ArtistPage, ArtistState, TopSongsShown};
use crate::MusicLibrary;
use crate::background::Change;
use crate::shell::Shell;
use crate::shell::known_pages::shared;
use crate::shell::library::PageId;

pub(super) const DETAIL_TASK: &str = "loom-artist-detail";
pub(super) const INFO_TASK: &str = "loom-artist-info";
pub(super) const TOP_SONGS_TASK: &str = "loom-artist-top-songs";
pub(super) const TOP_SONG_COUNT: u16 = 10;

impl Shell {
    pub(in crate::shell) fn load_artist(&mut self, owner: PageId, page: PageId) {
        let Some((library, artist)) = self.artist_source(owner, page) else {
            return;
        };
        let name = self
            .artist_page_mut(owner, page)
            .and_then(|current| current.title.clone());
        if let Some(current) = self.artist_page_mut(owner, page) {
            current.top_songs_of = None;
        }
        self.start_artist_detail(owner, page, Arc::clone(&library), artist.clone());
        self.start_artist_info(owner, page, library, artist);
        if let Some(name) = name {
            self.start_artist_top_songs(owner, page, name);
        }
    }

    pub(in crate::shell) fn show_known_artist(&mut self, owner: PageId) -> Change {
        let Some((page, known)) = self.browser_owned(owner).and_then(|browser| {
            let page = browser.artist.as_ref()?;
            let news = matches!(page.state, ArtistState::Loading) || page.top_songs_expected;
            let known = browser.known_artist(&page.artist).filter(|_| news)?;
            Some((page.id, known))
        }) else {
            return Change::Silent;
        };
        self.artist_page_mut(owner, page)
            .map_or(Change::Silent, |current| current.show_known(known))
    }

    fn artist_source(
        &self,
        owner: PageId,
        page: PageId,
    ) -> Option<(Arc<dyn MusicLibrary>, ArtistId)> {
        let browser = self.browser_owned(owner)?;
        let artist = browser.artist.as_ref().filter(|artist| artist.id == page)?;
        Some((Arc::clone(&browser.library), artist.artist.clone()))
    }

    fn artist_page_mut(&mut self, owner: PageId, page: PageId) -> Option<&mut ArtistPage> {
        self.browser_owned_mut(owner)?
            .artist
            .as_mut()
            .filter(|artist| artist.id == page)
    }

    fn start_artist_detail(
        &mut self,
        owner: PageId,
        page: PageId,
        library: Arc<dyn MusicLibrary>,
        artist: ArtistId,
    ) {
        let request = artist.clone();
        let reply = artist;
        let scheduled = self.background.run(
            DETAIL_TASK,
            move || library.artist(&request),
            move |shell, result, _| shell.apply_artist_detail(owner, page, &reply, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(current) = self.artist_page_mut(owner, page) {
                    current.detail_task = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the artist");
                if let Some(current) = self.artist_page_mut(owner, page)
                    && !matches!(current.state, ArtistState::Ready(_))
                {
                    current.state = ArtistState::Failed;
                }
            }
        }
    }

    pub(super) fn apply_artist_detail(
        &mut self,
        owner: PageId,
        page: PageId,
        artist: &ArtistId,
        result: Result<ArtistDetail, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let Some(current) = browser
            .artist
            .as_mut()
            .filter(|current| current.id == page && &current.artist == artist)
        else {
            return Change::Silent;
        };
        current.detail_task = None;
        let detail = match result {
            Ok(detail) => detail,
            Err(error) => {
                tracing::warn!(%error, "could not load the artist");
                if !matches!(current.state, ArtistState::Ready(_)) {
                    current.state = ArtistState::Failed;
                }
                return Change::Visible;
            }
        };
        let name = detail.artist.name.clone();
        let favorites = std::iter::once(StarTarget::Artist(detail.artist.id.clone())).chain(
            detail
                .albums
                .iter()
                .map(|album| StarTarget::Album(album.id.clone())),
        );
        let mut changes: Vec<Change> = favorites
            .map(|target| browser.annotations.forget_settled_favorite(&target))
            .collect();
        let answered = detail.clone();
        browser.known.keep_artist(answered.clone());
        changes.push(current.show_detail(detail.newest_first()));
        let other_name = current.top_songs_of.as_ref() != Some(&name);
        self.keep(owner, move |kept| kept.keep_artist(&answered));
        if other_name {
            self.start_artist_top_songs(owner, page, name);
        }
        Change::of(&changes)
    }

    fn start_artist_top_songs(&mut self, owner: PageId, page: PageId, name: String) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let Some(current) = self.artist_page_mut(owner, page) else {
            return;
        };
        let Ok(count) = SongCount::new(TOP_SONG_COUNT) else {
            return;
        };
        current.top_songs_of = Some(name.clone());
        let scheduled = self.background.run(
            TOP_SONGS_TASK,
            move || library.top_songs(&name, count),
            move |shell, result, _| shell.apply_artist_top_songs(owner, page, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(current) = self.artist_page_mut(owner, page) {
                    current.top_songs_task = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the artist's top songs");
                if let Some(current) = self.artist_page_mut(owner, page) {
                    current.top_songs_expected = false;
                }
            }
        }
    }

    pub(super) fn apply_artist_top_songs(
        &mut self,
        owner: PageId,
        page: PageId,
        result: Result<Vec<Track>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let Some(current) = browser.artist.as_mut().filter(|current| current.id == page) else {
            return Change::Silent;
        };
        current.top_songs_task = None;
        match result {
            Ok(tracks) => {
                let artist = current.artist.clone();
                let songs = shared(&tracks);
                browser.known.keep_top_songs(artist.clone(), songs.clone());
                let shown = current.show_top_songs(tracks);
                self.keep(owner, move |kept| kept.keep_top_songs(&artist, &songs));
                shown
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the artist's top songs");
                current.top_songs_expected = false;
                Change::Visible
            }
        }
    }

    fn start_artist_info(
        &mut self,
        owner: PageId,
        page: PageId,
        library: Arc<dyn MusicLibrary>,
        artist: ArtistId,
    ) {
        let request = artist.clone();
        let reply = artist;
        let scheduled = self.background.run(
            INFO_TASK,
            move || library.artist_info(&request),
            move |shell, result, _| shell.apply_artist_info(owner, page, &reply, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(current) = self.artist_page_mut(owner, page) {
                    current.info_task = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule loading the artist's details");
            }
        }
    }

    pub(super) fn apply_artist_info(
        &mut self,
        owner: PageId,
        page: PageId,
        artist: &ArtistId,
        result: Result<ArtistInfo, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let Some(current) = browser
            .artist
            .as_mut()
            .filter(|current| current.id == page && &current.artist == artist)
        else {
            return Change::Silent;
        };
        current.info_task = None;
        match result {
            Ok(info) => {
                let (artist, answered) = (artist.clone(), info.clone());
                browser.known.keep_artist_info(artist.clone(), info.clone());
                let shown = current.show_info(info);
                self.keep(owner, move |kept| kept.keep_artist_info(&artist, &answered));
                shown
            }
            Err(error) => {
                tracing::warn!(%error, "could not load the artist's details");
                Change::Silent
            }
        }
    }

    pub(super) fn toggle_artist_favorite(&mut self, artist: ArtistId) {
        let Some((owner, favorite)) = self.browser().and_then(|browser| {
            let page = browser.artist.as_ref()?;
            match &page.state {
                ArtistState::Ready(detail) if detail.artist.id == artist => {
                    Some((browser.id, detail.artist.favorite))
                }
                ArtistState::Ready(_) | ArtistState::Loading | ArtistState::Failed => None,
            }
        }) else {
            return;
        };
        let target = StarTarget::Artist(artist);
        self.toggle_favorite(owner, &target, favorite);
    }

    pub(super) fn show_top_songs(&mut self, owner: PageId, page: PageId, shown: TopSongsShown) {
        if let Some(current) = self.artist_page_mut(owner, page) {
            current.top_songs_shown = shown;
            current.top_songs.show_at_most(shown.most_rows());
        }
    }
}
