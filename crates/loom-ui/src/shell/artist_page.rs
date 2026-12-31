mod sections;

use std::sync::Arc;

use loom_domain::{ArtistDetail, ArtistId, ArtistInfo, CoverArtId, PlaybackState, Track, TrackId};
use loom_subsonic::{SongCount, StarTarget, SubsonicError};
use rune::{Cx, El, ScrollSpec, col};

use super::ambience::PageCover;
use super::instant_mix::MixSeed;
use super::library::PageId;
use super::page_picture::{PagePicture, pictured};
use super::{PageScroll, Shell};
use crate::background::{Change, Task};
use crate::page_picture::Framing;
use crate::status_text;
use crate::visual::fade_edges;
use crate::{ActiveTheme, CoverArea, MusicLibrary, TableHeight, TrackTable};

pub(super) const PAGE_KEY: &str = "artist-page";
pub(super) const ARTIST_HEART_ID: &str = "artist-heart";
pub(super) const START_MIX_ID: &str = "artist-start-mix";
pub(super) const START_MIX_LABEL: &str = "Start mix";
pub(super) const TOP_SONGS_LIST_ID: &str = "artist-top-songs";
pub(super) const ALBUM_TILE_PREFIX: &str = "artist-album";
pub(super) const SIMILAR_TILE_PREFIX: &str = "similar-artist";
const DETAIL_TASK: &str = "loom-artist-detail";
const INFO_TASK: &str = "loom-artist-info";
const TOP_SONGS_TASK: &str = "loom-artist-top-songs";
const LOADING_LABEL: &str = "Loading artist…";
const FAILED_LABEL: &str = "Couldn't load this artist from the server.";
const TOP_SONG_COUNT: u16 = 10;
const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const HEADER_TOP: f32 = 172.0;
const PORTRAIT_FOCUS: f32 = 0.55;

pub struct ArtistPage {
    pub id: PageId,
    pub artist: ArtistId,
    pub title: Option<String>,
    pub scroll: PageScroll,
    pub(super) picture: PagePicture,
    state: ArtistState,
    info: ArtistInfo,
    detail_revision: u64,
    info_revision: u64,
    top_songs: TrackTable,
    detail_task: Option<Task>,
    info_task: Option<Task>,
    top_songs_task: Option<Task>,
}

enum ArtistState {
    Loading,
    Ready(ArtistDetail),
    Failed,
}

impl ArtistPage {
    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.top_songs.set_now_playing(now_playing);
    }

    pub(super) fn new(
        artist: ArtistId,
        id: PageId,
        scroll: PageScroll,
        picture: PagePicture,
    ) -> Self {
        Self {
            id,
            artist,
            title: None,
            scroll,
            picture,
            state: ArtistState::Loading,
            info: ArtistInfo::default(),
            detail_revision: 0,
            info_revision: 0,
            top_songs: TrackTable::new(TOP_SONGS_LIST_ID, TableHeight::Content).with_covers(),
            detail_task: None,
            info_task: None,
            top_songs_task: None,
        }
    }

    fn portrait(&self) -> Option<&CoverArtId> {
        match &self.state {
            ArtistState::Ready(detail) => detail.artist.cover_art.as_ref(),
            ArtistState::Loading | ArtistState::Failed => None,
        }
    }

    pub(super) fn page_cover(&self) -> PageCover<'_> {
        match &self.state {
            ArtistState::Loading => PageCover::Arriving,
            ArtistState::Ready(_) | ArtistState::Failed => self.portrait().into(),
        }
    }

    fn sections(&self, detail: &ArtistDetail) -> Vec<sections::ArtistSection> {
        use sections::ArtistSection;
        [
            (ArtistSection::Biography, self.info.biography.is_some()),
            (ArtistSection::TopSongs, !self.top_songs.is_empty()),
            (ArtistSection::Albums, !detail.albums.is_empty()),
            (
                ArtistSection::SimilarArtists,
                !self.info.similar_artists.is_empty(),
            ),
        ]
        .into_iter()
        .filter_map(|(section, shown)| shown.then_some(section))
        .collect()
    }

    #[cfg(test)]
    fn shown_sections(&self) -> Vec<sections::ArtistSection> {
        match &self.state {
            ArtistState::Ready(detail) => self.sections(detail),
            ArtistState::Loading | ArtistState::Failed => Vec::new(),
        }
    }
}

impl Shell {
    pub(in crate::shell) fn load_artist(&mut self, owner: PageId, page: PageId) {
        let Some((library, artist)) = self.artist_source(owner, page) else {
            return;
        };
        self.start_artist_detail(owner, page, Arc::clone(&library), artist.clone());
        self.start_artist_info(owner, page, library, artist);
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

    fn apply_artist_detail(
        &mut self,
        owner: PageId,
        page: PageId,
        artist: &ArtistId,
        result: Result<ArtistDetail, SubsonicError>,
    ) -> Change {
        let refreshed = {
            let Some(current) = self
                .artist_page_mut(owner, page)
                .filter(|current| &current.artist == artist)
            else {
                return Change::Silent;
            };
            current.detail_task = None;
            match result {
                Ok(detail) => {
                    let name = detail.artist.name.clone();
                    let favorites = std::iter::once(StarTarget::Artist(detail.artist.id.clone()))
                        .chain(
                            detail
                                .albums
                                .iter()
                                .map(|album| StarTarget::Album(album.id.clone())),
                        )
                        .collect::<Vec<_>>();
                    current.title = Some(name.clone());
                    current.state = ArtistState::Ready(detail);
                    current.detail_revision += 1;
                    Some((name, favorites))
                }
                Err(error) => {
                    tracing::warn!(%error, "could not load the artist");
                    if !matches!(current.state, ArtistState::Ready(_)) {
                        current.state = ArtistState::Failed;
                    }
                    None
                }
            }
        };
        if let Some((name, favorites)) = refreshed {
            if let Some(browser) = self.browser_owned_mut(owner) {
                for target in &favorites {
                    browser.annotations.forget_settled_favorite(target);
                }
            }
            self.start_artist_top_songs(owner, page, &name);
        }
        Change::Visible
    }

    fn start_artist_top_songs(&mut self, owner: PageId, page: PageId, name: &str) {
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        let Ok(count) = SongCount::new(TOP_SONG_COUNT) else {
            return;
        };
        let name = name.to_owned();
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
            }
        }
    }

    fn apply_artist_top_songs(
        &mut self,
        owner: PageId,
        page: PageId,
        result: Result<Vec<Track>, SubsonicError>,
    ) -> Change {
        let Some(current) = self.artist_page_mut(owner, page) else {
            return Change::Silent;
        };
        current.top_songs_task = None;
        match result {
            Ok(tracks) => current.top_songs.set_tracks(tracks),
            Err(error) => tracing::warn!(%error, "could not load the artist's top songs"),
        }
        Change::Visible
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

    fn apply_artist_info(
        &mut self,
        owner: PageId,
        page: PageId,
        artist: &ArtistId,
        result: Result<ArtistInfo, SubsonicError>,
    ) -> Change {
        let Some(current) = self
            .artist_page_mut(owner, page)
            .filter(|current| &current.artist == artist)
        else {
            return Change::Silent;
        };
        current.info_task = None;
        match result {
            Ok(info) => {
                current.info = info;
                current.info_revision += 1;
            }
            Err(error) => tracing::warn!(%error, "could not load the artist's details"),
        }
        Change::Visible
    }

    fn toggle_artist_favorite(&mut self, artist: ArtistId) {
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

    fn start_artist_mix(&mut self, artist: ArtistId) {
        self.start_mix(MixSeed::Artist(artist));
    }
}

pub(super) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme, page: &ArtistPage) -> El {
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let portrait = pictured(theme, page.portrait());
    if let Some(browser) = shell.browser() {
        let framing = Framing {
            width: shell.page_width(cx),
            focus: PORTRAIT_FOCUS,
        };
        page.picture
            .follow(&browser.covers, portrait, framing, theme);
    }
    let top = if portrait.is_some() {
        HEADER_TOP
    } else {
        PAGE_PADDING
    };
    let body = match &page.state {
        ArtistState::Loading => status_text(LOADING_LABEL, palette, scale),
        ArtistState::Failed => status_text(FAILED_LABEL, palette, scale),
        ArtistState::Ready(detail) => sections::render_detail(shell, cx, theme, page, detail),
    };
    let content = col()
        .key(PAGE_KEY)
        .w_full()
        .padding(PAGE_PADDING)
        .pt(top)
        .pb(PAGE_BOTTOM_PADDING)
        .children(page.picture.render())
        .child(body);
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .fill(palette.page_surface.into())
            .child(content),
    );
    let owner = page.id;
    page.scroll
        .attach(viewport)
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                for name in [
                    sections::ARTIST_PORTRAIT_AREA,
                    sections::ALBUMS_COVERS_AREA,
                    sections::SIMILAR_COVERS_AREA,
                ] {
                    browser.covers.hide(CoverArea::owned(name, owner.value()));
                }
            }
        })
}

#[cfg(test)]
mod tests;
