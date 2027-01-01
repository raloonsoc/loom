mod covers;
mod header;
mod load;
mod releases;
mod sections;

use loom_domain::{
    Album, ArtistDetail, ArtistId, ArtistInfo, CoverArtId, PlaybackState, Track, TrackId,
};
use rune::{Cx, El, Image, Spring, col};

use super::ambience::PageCover;
use super::chrome::{PAGE_BOTTOM, page_left, under_the_chrome};
use super::known_pages::{KnownArtist, KnownSongs};
use super::library::PageId;
use super::page_header::{self, Shape};
use super::page_picture::{PagePicture, pictured};
use super::{PageScroll, Shell};
use crate::background::{Change, Task};
use crate::page_picture::{self, Framing};
use crate::{ActiveTheme, CoverCache, TrackTable, status_text};

pub(super) const PAGE_KEY: &str = "artist-page";
pub(super) const TOP_SONGS_LIST_ID: &str = "artist-top-songs";
const LOADING_LABEL: &str = "Loading artist…";
const FAILED_LABEL: &str = "Couldn't load this artist from the server.";
const PAGE_PADDING: f32 = 40.0;
const FEW_TOP_SONGS: usize = 5;
const DETAIL_KEY: &str = "artist-detail";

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
    top_songs_shown: TopSongsShown,
    top_songs_expected: bool,
    top_songs_of: Option<String>,
    detail_task: Option<Task>,
    info_task: Option<Task>,
    top_songs_task: Option<Task>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TopSongsShown {
    Few,
    All,
}

impl TopSongsShown {
    const fn most_rows(self) -> usize {
        match self {
            Self::Few => FEW_TOP_SONGS,
            Self::All => usize::MAX,
        }
    }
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
        let mut top_songs = TrackTable::new(TOP_SONGS_LIST_ID).with_covers();
        top_songs.show_at_most(TopSongsShown::Few.most_rows());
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
            top_songs,
            top_songs_shown: TopSongsShown::Few,
            top_songs_expected: false,
            top_songs_of: None,
            detail_task: None,
            info_task: None,
            top_songs_task: None,
        }
    }

    pub(super) fn albums(&self) -> &[Album] {
        match &self.state {
            ArtistState::Ready(detail) => &detail.albums,
            ArtistState::Loading | ArtistState::Failed => &[],
        }
    }

    fn show_detail(&mut self, detail: ArtistDetail) -> Change {
        if matches!(&self.state, ArtistState::Ready(shown) if *shown == detail) {
            return Change::Silent;
        }
        self.title = Some(detail.artist.name.clone());
        self.state = ArtistState::Ready(detail);
        self.detail_revision += 1;
        Change::Visible
    }

    fn show_info(&mut self, info: ArtistInfo) -> Change {
        if self.info == info {
            return Change::Silent;
        }
        self.info = info;
        self.info_revision += 1;
        Change::Visible
    }

    fn show_top_songs(&mut self, tracks: Vec<Track>) -> Change {
        let expected = std::mem::take(&mut self.top_songs_expected);
        if !expected && self.top_songs.tracks() == tracks {
            return Change::Silent;
        }
        self.top_songs.set_tracks(tracks);
        Change::Visible
    }

    fn show_known(&mut self, known: KnownArtist) -> Change {
        let mut changes = vec![self.show_detail(known.detail)];
        changes.extend(known.info.map(|info| self.show_info(info)));
        match known.top_songs {
            KnownSongs::Here(tracks) => changes.push(self.show_top_songs(tracks)),
            KnownSongs::Expected if self.top_songs.is_empty() => {
                self.top_songs_expected = true;
                changes.push(Change::Visible);
            }
            KnownSongs::Expected | KnownSongs::Unknown => {}
        }
        Change::of(&changes)
    }

    fn picture(&self, covers: &CoverCache<Shell>) -> Option<&CoverArtId> {
        let ArtistState::Ready(detail) = &self.state else {
            return None;
        };
        detail
            .artist
            .cover_art
            .as_ref()
            .filter(|photo| !covers.is_unavailable(photo))
            .or_else(|| detail.newest_cover())
    }

    pub(super) fn page_cover(&self, covers: &CoverCache<Shell>) -> PageCover<'_> {
        match &self.state {
            ArtistState::Loading => PageCover::Arriving,
            ArtistState::Ready(_) | ArtistState::Failed => self.picture(covers).into(),
        }
    }

    fn sections(&self, detail: &ArtistDetail) -> Vec<sections::ArtistSection> {
        use sections::ArtistSection;
        let short = detail
            .albums
            .iter()
            .filter(|album| album.is_short())
            .count();
        [
            (
                ArtistSection::TopSongs,
                self.top_songs_expected || !self.top_songs.is_empty(),
            ),
            (ArtistSection::Albums, short < detail.albums.len()),
            (ArtistSection::Singles, short > 0),
            (
                ArtistSection::SimilarArtists,
                !self.info.similar_artists.is_empty(),
            ),
            (ArtistSection::Biography, self.info.biography.is_some()),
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

pub(super) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme, page: &ArtistPage) -> El {
    let Some(browser) = shell.browser() else {
        return rune::el();
    };
    let palette = &theme.palette;
    let scale = cx.env().scale;
    let mode = shell.sidebar_mode();
    let picture = pictured(theme, page.picture(&browser.covers));
    let photo = picture
        .and_then(|id| browser.covers.sharpest(id))
        .and_then(Image::size);
    let page_room = shell.page_width(cx) - 2.0 * PAGE_PADDING;
    let framing = |title_top| Framing {
        width: cx.window_width(),
        left: page_left(mode),
        focus: page_picture::FACE_FOCUS,
        title_top,
        name_left: Some(page_left(mode) + PAGE_PADDING),
    };
    let room = photo.map_or(page_room, |size| {
        page_picture::name_room(size, framing(0.0)).min(page_room)
    });
    let title_top = page_header::title_top(page.title.as_deref().unwrap_or_default(), room, scale);
    page.picture
        .follow(&browser.covers, picture, framing(title_top), theme);
    let shape = if picture.is_some() {
        Shape::over_the_picture(title_top)
    } else {
        Shape::on_the_page(PAGE_PADDING)
    };
    let body = match &page.state {
        ArtistState::Loading => status_text(LOADING_LABEL, palette, scale),
        ArtistState::Failed => status_text(FAILED_LABEL, palette, scale),
        ArtistState::Ready(detail) => col()
            .key(DETAIL_KEY)
            .w_full()
            .motion(Spring::NONE)
            .child(header::render(
                browser,
                page,
                detail,
                shape.backing,
                room,
                theme,
                scale,
            ))
            .child(sections::render(
                browser, cx, theme, page, detail, page_room,
            )),
    };
    let content = col()
        .key(PAGE_KEY)
        .w_full()
        .px(PAGE_PADDING)
        .pt(shape.top)
        .pb(PAGE_BOTTOM)
        .child(body);
    let viewport = under_the_chrome(
        theme,
        mode,
        page.picture.render(),
        shape.covered_after,
        content,
    );
    let owner = page.id;
    page.scroll
        .attach(viewport)
        .on_unmount(move |shell: &mut Shell, _| {
            for name in [
                covers::PORTRAIT_AREA,
                covers::ALBUMS_AREA,
                covers::SINGLES_AREA,
                covers::SIMILAR_AREA,
            ] {
                covers::hide(shell, name, owner);
            }
        })
}

#[cfg(test)]
mod tests;
