use std::collections::HashSet;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, FontWeight, InteractiveElement, IntoElement,
    ParentElement, ScrollHandle, SharedString, StatefulInteractiveElement, Styled, TestSupportExt,
    div, px,
};
use loom_domain::{Album, ArtistId, CoverArtId, Track};
use loom_subsonic::{SongCount, SubsonicError};

use super::HomePage;
use super::shelves::{HomeRow, render_row};
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::cover_cache::CoverCache;
use crate::app_shell::instant_mix::{MIX_SIZE, MixSeed};
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

pub(super) const CARD_PREFIX: &str = "home-mix";
const HEADING: &str = "Made for you";
const MIX_SUFFIX: &str = " Mix";
const FEATURING: &str = "With ";
const FEATURED_ARTISTS: usize = 3;
const NAME_SEPARATOR: &str = ", ";
pub(super) const MAX_MIXES: usize = 4;

const CARD_WIDTH: f32 = 220.0;
const CARD_PADDING: f32 = 16.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_GAP: f32 = 12.0;
const COVER_SIZE: f32 = 56.0;
const TITLE_SIZE: f32 = 15.0;
const SUBTITLE_SIZE: f32 = 12.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MixSource {
    pub(super) artist: ArtistId,
    pub(super) name: String,
    pub(super) cover: Option<CoverArtId>,
}

pub(super) struct Mix {
    pub(super) source: MixSource,
    pub(super) title: SharedString,
    pub(super) subtitle: SharedString,
    pub(super) tracks: Vec<Track>,
}

pub(super) fn mix_sources(most_played: &[Album]) -> Vec<MixSource> {
    let mut seen = HashSet::new();
    most_played
        .iter()
        .filter_map(|album| {
            let artist = album
                .artists
                .artists
                .iter()
                .find(|artist| artist.id.is_some())?;
            let id = artist.id.clone()?;
            seen.insert(id.clone()).then(|| MixSource {
                artist: id,
                name: artist.name.clone(),
                cover: album.cover_art.clone(),
            })
        })
        .take(MAX_MIXES)
        .collect()
}

pub(super) fn fetch_mix(
    library: &dyn MusicLibrary,
    source: MixSource,
) -> Result<Option<Mix>, SubsonicError> {
    let Ok(count) = SongCount::new(MIX_SIZE) else {
        return Ok(None);
    };
    let seed = MixSeed::Artist(source.artist.clone());
    let songs = seed.fetch(library, count)?;
    Ok(seed.queue(songs).map(|tracks| Mix {
        title: format!("{}{MIX_SUFFIX}", source.name).into(),
        subtitle: featuring(&source, &tracks).into(),
        source,
        tracks,
    }))
}

fn featuring(source: &MixSource, tracks: &[Track]) -> String {
    let mut seen = HashSet::new();
    let names = tracks
        .iter()
        .filter_map(|track| track.artists.display.as_deref())
        .filter(|name| *name != source.name && seen.insert(*name))
        .take(FEATURED_ARTISTS)
        .collect::<Vec<_>>();
    if names.is_empty() {
        return String::new();
    }
    format!("{FEATURING}{}", names.join(NAME_SEPARATOR))
}

pub(super) fn render_made_for_you(
    mixes: &[Mix],
    covers: &Entity<CoverCache>,
    scroll: &ScrollHandle,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let cards = mixes
        .iter()
        .enumerate()
        .map(|(position, mix)| {
            let cover = mix
                .source
                .cover
                .as_ref()
                .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
            div()
                .id((CARD_PREFIX, position))
                .test_support()
                .w(px(CARD_WIDTH))
                .flex_none()
                .p(px(CARD_PADDING))
                .flex()
                .items_center()
                .gap(px(CARD_GAP))
                .rounded(px(CARD_RADIUS))
                .bg(palette(cx).icon_surface)
                .cursor_pointer()
                .hover(|card| card.bg(palette(cx).hover_background))
                .on_click(cx.listener(move |home, _, _, cx| home.play_mix(position, cx)))
                .child(render_cover(
                    cover,
                    IconName::Artist,
                    px(COVER_SIZE),
                    TileShape::Round,
                    cx,
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .text_size(px(TITLE_SIZE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .truncate()
                                .child(mix.title.clone()),
                        )
                        .child(
                            div()
                                .text_size(px(SUBTITLE_SIZE))
                                .text_color(palette(cx).muted_text)
                                .truncate()
                                .child(mix.subtitle.clone()),
                        ),
                )
                .into_any_element()
        })
        .collect();
    render_row(HEADING, None, HomeRow::MadeForYou, scroll, cards, cx)
}

impl HomePage {
    pub(super) fn load_mixes(&mut self, sources: Vec<MixSource>, cx: &mut Context<Self>) {
        if sources == self.mix_sources {
            return;
        }
        self.mixes.clear();
        self.mix_sources.clone_from(&sources);
        self.mix_loading = sources
            .into_iter()
            .map(|source| {
                let library = Arc::clone(&self.services.library);
                cx.spawn(async move |home, cx| {
                    let result = cx
                        .background_spawn(async move { fetch_mix(library.as_ref(), source) })
                        .await;
                    if home
                        .update(cx, |home, cx| home.finish_mix(result, cx))
                        .is_err()
                    {
                        tracing::debug!("the home page closed before a mix loaded");
                    }
                })
            })
            .collect();
    }

    fn finish_mix(&mut self, result: Result<Option<Mix>, SubsonicError>, cx: &mut Context<Self>) {
        let mix = match result {
            Ok(Some(mix)) => mix,
            Ok(None) => return,
            Err(error) => {
                tracing::warn!(%error, "could not load a mix for the home page");
                return;
            }
        };
        if !self.mix_sources.contains(&mix.source) {
            return;
        }
        self.mixes.push(mix);
        let order = &self.mix_sources;
        self.mixes
            .sort_by_key(|mix| order.iter().position(|source| *source == mix.source));
        cx.notify();
    }

    fn play_mix(&self, position: usize, cx: &mut Context<Self>) {
        let (Some(mix), Some(player)) = (self.mixes.get(position), &self.services.player) else {
            return;
        };
        let tracks = mix.tracks.clone();
        player.update(cx, |player, _| player.play(tracks, 0));
    }
}
