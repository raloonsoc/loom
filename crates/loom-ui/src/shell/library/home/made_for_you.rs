use std::collections::HashSet;

use loom_domain::{Album, ArtistId, CoverArtId, Track};
use loom_subsonic::{SongCount, SubsonicError};
use rune::{Cursor, El, Spring, Tx, col, row, text};

use super::super::super::album_tile::{TileShape, render_cover};
use super::Home;
use super::shelves::{HomeRow, RowArgs, RowContext, render_row};
use crate::shell::Shell;
use crate::shell::album_tile::COLUMN_GAP;
use crate::shell::instant_mix::{MIX_SIZE, MixSeed};
use crate::theme::gpui_text_style;
use crate::visual::surface_press;
use crate::{CoverCache, IconName, MusicLibrary};

pub(super) const CARD_PREFIX: &str = "home-mix";
pub(super) const HEADING: &str = "Made for you";
const MAX_MIXES: usize = 4;
const MIX_SUFFIX: &str = " Mix";
const WITH_PREFIX: &str = "With ";
const NAME_SEPARATOR: &str = ", ";
const MAX_FEATURING: usize = 3;

const CARD_WIDTH: f32 = 220.0;
const CARD_PADDING: f32 = 16.0;
const CARD_RADIUS: f32 = 12.0;
const CARD_GAP: f32 = 12.0;
const COVER_SIZE: f32 = 56.0;
const TITLE_SIZE: f32 = 15.0;
const SUBTITLE_SIZE: f32 = 12.0;
const SEMIBOLD: f32 = 600.0;
const REGULAR: f32 = 400.0;
const ZERO: f32 = 0.0;
const GROW: f32 = 1.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MixSource {
    artist: ArtistId,
    name: String,
    cover: Option<CoverArtId>,
}

#[derive(Debug, Clone)]
pub(super) struct Mix {
    pub(super) source: MixSource,
    title: String,
    subtitle: String,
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
        title: format!("{}{MIX_SUFFIX}", source.name),
        subtitle: featuring(&source, &tracks),
        source,
        tracks,
    }))
}

fn featuring(source: &MixSource, tracks: &[Track]) -> String {
    let mut seen = HashSet::new();
    let names: Vec<&str> = tracks
        .iter()
        .filter_map(|track| track.artists.display.as_deref())
        .filter(|name| *name != source.name)
        .filter(|name| seen.insert(*name))
        .take(MAX_FEATURING)
        .collect();
    if names.is_empty() {
        String::new()
    } else {
        format!("{WITH_PREFIX}{}", names.join(NAME_SEPARATOR))
    }
}

pub(super) fn render_made_for_you(
    home: &Home,
    covers: &CoverCache<crate::shell::Shell>,
    ctx: &RowContext<'_>,
) -> Option<El> {
    if home.mixes.is_empty() {
        return None;
    }
    let palette = &ctx.theme.palette;
    let cards: Vec<El> = home
        .mixes
        .iter()
        .enumerate()
        .map(|(position, mix)| {
            let card = row()
                .key(format!("{CARD_PREFIX}-{position}"))
                .w(CARD_WIDTH)
                .shrink_by(ZERO)
                .padding(CARD_PADDING)
                .items_center()
                .gap(CARD_GAP)
                .radius(CARD_RADIUS)
                .fill(palette.icon_surface.into())
                .hover_fill(palette.hover_background.into())
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .on_press(move |shell: &mut Shell, _: &mut Tx| shell.play_mix(position))
                .focusable(false)
                .child(render_cover(
                    mix.source.cover.as_ref().and_then(|art| covers.image(art)),
                    IconName::Artist,
                    COVER_SIZE,
                    TileShape::Round,
                    palette,
                ))
                .child(
                    col()
                        .grow(GROW)
                        .min_w(ZERO)
                        .child(
                            text(mix.title.clone())
                                .w_full()
                                .truncate()
                                .motion(Spring::NONE)
                                .font(gpui_text_style(TITLE_SIZE, SEMIBOLD, ctx.scale))
                                .color(palette.text.into()),
                        )
                        .child(
                            text(mix.subtitle.clone())
                                .w_full()
                                .truncate()
                                .motion(Spring::NONE)
                                .font(gpui_text_style(SUBTITLE_SIZE, REGULAR, ctx.scale))
                                .color(palette.muted_text.into()),
                        ),
                );
            surface_press(card)
        })
        .collect();
    let ids: HashSet<CoverArtId> = home
        .mixes
        .iter()
        .filter_map(|mix| mix.source.cover.clone())
        .collect();
    Some(render_row(
        RowArgs {
            row: HomeRow::MadeForYou,
            heading: HEADING,
            see_all: None,
            covers: CARD_PREFIX,
            revision: home.cover_revision(CARD_PREFIX),
            ids,
            body: row().gap(COLUMN_GAP).children(cards),
        },
        home.row_metrics[HomeRow::MadeForYou.index()],
        ctx,
    ))
}
