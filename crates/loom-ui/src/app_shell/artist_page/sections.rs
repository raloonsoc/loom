use gpui_kit::{AnyElement, App, Context, IntoElement, ParentElement, Pixels, Styled, div, px};
use loom_domain::ArtistDetail;

use super::{ALBUM_TILE_PREFIX, ArtistPage};
use crate::app_shell::album_tile::{AlbumSubtitle, render_album_tiles, render_artist_tiles};
use crate::app_shell::page_section::render_section;
use crate::theme::palette;

const SIMILAR_TILE_PREFIX: &str = "similar-artist";
const BIOGRAPHY_HEADING: &str = "About";
const TOP_SONGS_HEADING: &str = "Top songs";
const ALBUMS_HEADING: &str = "Albums";
const SIMILAR_ARTISTS_HEADING: &str = "Similar artists";
const BIOGRAPHY_SIZE: f32 = 14.0;
const BIOGRAPHY_MAX_WIDTH: f32 = 720.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell) enum ArtistSection {
    Biography,
    TopSongs,
    Albums,
    SimilarArtists,
}

impl ArtistSection {
    const fn heading(self) -> &'static str {
        match self {
            Self::Biography => BIOGRAPHY_HEADING,
            Self::TopSongs => TOP_SONGS_HEADING,
            Self::Albums => ALBUMS_HEADING,
            Self::SimilarArtists => SIMILAR_ARTISTS_HEADING,
        }
    }
}

impl ArtistPage {
    pub(in crate::app_shell) fn sections(
        &self,
        detail: &ArtistDetail,
        cx: &App,
    ) -> Vec<ArtistSection> {
        [
            (ArtistSection::Biography, self.info.biography.is_some()),
            (
                ArtistSection::TopSongs,
                !self.top_songs.read(cx).tracks().is_empty(),
            ),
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
    pub(in crate::app_shell) fn shown_sections(&self, cx: &App) -> Vec<ArtistSection> {
        match &self.state {
            super::ArtistState::Ready(detail) => self.sections(detail, cx),
            super::ArtistState::Loading | super::ArtistState::Failed => Vec::new(),
        }
    }

    pub(super) fn render_artist_section(
        &self,
        section: ArtistSection,
        detail: &ArtistDetail,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = match section {
            ArtistSection::Biography => div()
                .max_w(px(BIOGRAPHY_MAX_WIDTH))
                .text_size(px(BIOGRAPHY_SIZE))
                .text_color(palette(cx).muted_text)
                .child(self.info.biography.clone().unwrap_or_default())
                .into_any_element(),
            ArtistSection::TopSongs => self.top_songs.clone().into_any_element(),
            ArtistSection::Albums => render_album_tiles(
                ALBUM_TILE_PREFIX,
                &detail.albums,
                AlbumSubtitle::Year,
                &self.covers,
                self.menu.as_ref(),
                width,
                cx,
            ),
            ArtistSection::SimilarArtists => render_artist_tiles(
                SIMILAR_TILE_PREFIX,
                &self.info.similar_artists,
                &self.covers,
                width,
                cx,
            ),
        };
        render_section(section.heading(), body)
    }
}
