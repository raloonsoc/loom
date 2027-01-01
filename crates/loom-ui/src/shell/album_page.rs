use loom_domain::{AlbumDetail, AlbumId, CoverArtId, PlaybackState, SidebarMode, TrackId};
use rune::{Cx, El, TextEdit, col};

mod favorites;
mod header;
mod load;
mod loaded;
mod menus;
mod ratings;
mod release;
mod title;
mod tracks;

pub(in crate::shell) use menus::MORE_TRACK_LABEL;

#[cfg(test)]
mod tests;

pub(super) use loaded::format_duration;
use loaded::{LoadedAlbum, Songs, TrackRow};

use super::Shell;
use super::ambience::PageCover;
use super::chrome::{PAGE_BOTTOM, page_left, under_the_chrome};
use super::cover_flight::CoverFlight;
use super::library::{Browser, PageId};
use super::page_header::{self, Shape};
use super::page_picture::{PagePicture, pictured};
use super::page_scroll::PageScroll;
use crate::page_picture::Framing;
use crate::{ActiveTheme, CoverArea, status_text};

pub(in crate::shell) const ALBUM_COVER_AREA: &str = "album-page";
pub(in crate::shell) const FILTER_ID: &str = "album-filter";
pub(in crate::shell) const FILTER_PLACEHOLDER: &str = "Filter songs";
#[cfg(test)]
pub(in crate::shell) use header::PLAY_ID;
#[cfg(test)]
pub(in crate::shell) use {header::TITLE_ID, tracks::track_id};
const PAGE_ID: &str = "album-page";
const LOADING_LABEL: &str = "Loading album…";
const FAILED_LABEL: &str = "Couldn't load this album from the server.";
const SONGS_LOADING_LABEL: &str = "Loading songs…";
const SONGS_FAILED_LABEL: &str = "Couldn't load the songs from the server.";
const SUMMARY_SEPARATOR: &str = " · ";

const PAGE_PADDING: f32 = 40.0;
const COVER_FOCUS: f32 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Playing {
    From(usize),
    Shuffled,
}

enum AlbumState {
    Loading,
    Ready(Box<LoadedAlbum>),
    Failed,
}

pub struct AlbumPage {
    pub id: PageId,
    pub album: AlbumId,
    pub title: Option<String>,
    pub scroll: PageScroll,
    pub(super) picture: PagePicture,
    cover_area: CoverArea,
    state: AlbumState,
    loading: Option<crate::Task>,
    artist_loading: Option<crate::Task>,
    wanted: Option<Playing>,
    filter: TextEdit,
    now_playing: Option<(TrackId, PlaybackState)>,
    flight: Option<CoverFlight>,
    cover_hidden: bool,
}

impl AlbumPage {
    pub(super) fn new(
        id: PageId,
        album: AlbumId,
        scroll: PageScroll,
        picture: PagePicture,
    ) -> Self {
        let cover_area = CoverArea::owned(ALBUM_COVER_AREA, id.value());
        Self {
            id,
            album,
            title: None,
            scroll,
            picture,
            cover_area,
            state: AlbumState::Loading,
            loading: None,
            artist_loading: None,
            wanted: None,
            filter: TextEdit::default(),
            now_playing: None,
            flight: None,
            cover_hidden: false,
        }
    }

    pub(super) fn fly_from(&mut self, flight: CoverFlight) {
        self.flight = Some(flight);
    }

    fn flight_key(&self) -> Option<&str> {
        self.flight
            .as_ref()
            .filter(|_| !self.cover_hidden)
            .map(|flight| flight.key.as_str())
    }

    pub fn set_now_playing(&mut self, now_playing: Option<(TrackId, PlaybackState)>) {
        self.now_playing = now_playing;
    }

    pub(in crate::shell) fn ready_filter(&self) -> Option<&TextEdit> {
        matches!(&self.state, AlbumState::Ready(_)).then_some(&self.filter)
    }

    pub(in crate::shell) fn ready_filter_mut(&mut self) -> Option<&mut TextEdit> {
        matches!(&self.state, AlbumState::Ready(_)).then_some(&mut self.filter)
    }

    fn cover_art(&self) -> Option<&CoverArtId> {
        match &self.state {
            AlbumState::Ready(album) => album.cover_art.as_ref(),
            AlbumState::Loading => self.flight.as_ref()?.cover.as_ref(),
            AlbumState::Failed => None,
        }
    }

    pub(super) fn page_cover(&self) -> PageCover<'_> {
        match (&self.state, self.cover_art()) {
            (AlbumState::Loading, None) => PageCover::Arriving,
            (_, cover) => cover.into(),
        }
    }

    fn show_album(&mut self, state: AlbumState) {
        let previous = std::mem::replace(&mut self.state, state);
        match (&mut self.state, previous) {
            (AlbumState::Failed, AlbumState::Ready(mut shown)) => {
                if shown.songs == Songs::Coming {
                    shown.songs = Songs::Missing;
                }
                self.state = AlbumState::Ready(shown);
            }
            (AlbumState::Ready(loaded), AlbumState::Ready(shown)) => {
                loaded.artist_cover = loaded.artist_cover.take().or(shown.artist_cover);
            }
            _ => {}
        }
        self.title = match &self.state {
            AlbumState::Ready(album) => Some(album.title.clone()),
            AlbumState::Loading | AlbumState::Failed => None,
        };
    }

    fn is_playing(&self, index: usize) -> bool {
        let AlbumState::Ready(album) = &self.state else {
            return false;
        };
        self.now_playing.as_ref().is_some_and(|(track, _)| {
            album
                .tracks
                .get(index)
                .is_some_and(|playing| playing.id == *track)
        })
    }

    fn visible_positions(&self) -> Vec<usize> {
        let AlbumState::Ready(album) = &self.state else {
            return Vec::new();
        };
        let query = self.filter.text.trim().to_lowercase();
        album
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.search.contains(&query))
            .map(|(index, _)| index)
            .collect()
    }

    fn known_title(&self) -> &str {
        self.title
            .as_deref()
            .or_else(|| Some(self.flight.as_ref()?.title.as_str()))
            .unwrap_or_default()
    }

    fn loaded(&self) -> Option<&LoadedAlbum> {
        match &self.state {
            AlbumState::Ready(album) => Some(album),
            AlbumState::Loading | AlbumState::Failed => None,
        }
    }

    fn has_songs(&self) -> bool {
        self.loaded()
            .is_some_and(|album| album.songs == Songs::Here)
    }

    fn shows(&self, detail: &AlbumDetail) -> bool {
        self.loaded().is_some_and(|shown| {
            shown.songs == Songs::Here
                && shown.album == detail.album
                && shown.tracks == detail.tracks
        })
    }

    #[cfg(test)]
    fn track_count(&self) -> usize {
        self.loaded().map_or(0, |album| album.tracks.len())
    }

    #[cfg(test)]
    fn visible(&self) -> Vec<usize> {
        self.visible_positions()
    }
}

pub(crate) fn render(
    browser: &Browser,
    page: &AlbumPage,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    mode: SidebarMode,
) -> El {
    let palette = &theme.palette;
    let cover = pictured(theme, page.cover_art());
    let room = cx.window_width() - page_left(mode) - 2.0 * PAGE_PADDING - header::HEADER_LEFT;
    let title_top = page_header::title_top(page.known_title(), room, scale);
    let framing = Framing {
        width: cx.window_width(),
        left: page_left(mode),
        focus: COVER_FOCUS,
        title_top,
        name_left: None,
    };
    page.picture.follow(&browser.covers, cover, framing, theme);
    let shape = if cover.is_some() {
        Shape::over_the_picture(title_top)
    } else {
        Shape::on_the_page(PAGE_PADDING)
    };
    let body = match &page.state {
        AlbumState::Loading => header::arriving(
            browser,
            page,
            shape.backing,
            palette,
            status_text(LOADING_LABEL, palette, scale),
        ),
        AlbumState::Failed => status_text(FAILED_LABEL, palette, scale),
        AlbumState::Ready(album) => col()
            .w_full()
            .child(header::render(
                browser,
                page,
                album,
                shape.backing,
                room,
                theme,
                scale,
            ))
            .child(match album.songs {
                Songs::Here => tracks::render(browser, page, album, cx, theme, scale),
                Songs::Coming => status_text(SONGS_LOADING_LABEL, palette, scale),
                Songs::Missing => status_text(SONGS_FAILED_LABEL, palette, scale),
            }),
    };
    let owner = browser.id;
    let page_id = page.id;
    let cover_area = page.cover_area;
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .pt(shape.top)
        .px(PAGE_PADDING)
        .pb(PAGE_BOTTOM)
        .on_mount(move |shell: &mut Shell, _| {
            shell.sync_album_covers(owner, page_id);
        })
        .on_unmount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_owned_mut(owner) {
                browser.covers.hide(cover_area);
            }
        })
        .child(body);
    let flown = cover.and_then(|_| header::dissolving(browser, page, page_left(mode)));
    let viewport = under_the_chrome(
        theme,
        mode,
        page.picture.render().into_iter().chain(flown),
        shape.covered_after,
        content,
    );
    let hidden = page.cover_hidden;
    page.scroll
        .attach_watching(viewport, move |shell: &mut Shell, offset, tx| {
            let now_hidden = offset >= shape.gone_after;
            if now_hidden == hidden {
                tx.live_only();
                return;
            }
            if let Some(page) = shell
                .browser_owned_mut(owner)
                .and_then(|browser| browser.album.as_mut())
                .filter(|page| page.id == page_id)
            {
                page.cover_hidden = now_hidden;
            }
        })
}

impl Shell {
    fn play_album_from(&mut self, owner: PageId, page: PageId, index: usize) {
        self.play_open_album(owner, page, Playing::From(index));
    }

    fn shuffle_album(&mut self, owner: PageId, page: PageId) {
        self.play_open_album(owner, page, Playing::Shuffled);
    }

    fn play_open_album(&mut self, owner: PageId, page: PageId, playing: Playing) {
        let Some(album) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.album.as_mut())
            .filter(|album| album.id == page)
        else {
            return;
        };
        let AlbumState::Ready(loaded) = &mut album.state else {
            return;
        };
        if loaded.songs == Songs::Here {
            let tracks = loaded.tracks.clone();
            match playing {
                Playing::From(index) => self.play_tracks(tracks, index),
                Playing::Shuffled => self.shuffle_tracks(tracks),
            }
            return;
        }
        let missing = loaded.songs == Songs::Missing;
        loaded.songs = Songs::Coming;
        album.wanted = Some(playing);
        if missing {
            self.start_album_detail_load(owner, page);
        }
    }
}
