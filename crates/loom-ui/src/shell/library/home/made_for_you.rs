use std::borrow::Cow;
use std::collections::HashSet;

use loom_domain::{Album, ArtistId, CoverArtId, DailyMix, Track};
use loom_subsonic::{SongCount, SubsonicError};
use rune::{El, Tx, row};

use super::Home;
use super::shelves::{HomeRow, RowArgs, RowContext, render_row};
use crate::shell::Shell;
use crate::shell::album_tile::{COLUMN_GAP, Tile, TileShape};
use crate::shell::instant_mix::{MIX_SIZE, MixSeed};
use crate::{CoverCache, IconName, MusicLibrary};

pub(super) const CARD_PREFIX: &str = "home-mix";
pub(super) const HEADING: &str = "Made for you";
const MAX_MIXES: usize = 4;
const MIX_SUFFIX: &str = " Mix";
const WITH_PREFIX: &str = "With ";
const ON_REPEAT_TITLE: &str = "On repeat";
const ON_REPEAT_SUBTITLE: &str = "Your most played lately";
const COMING_TEXT: &str = "\u{a0}";
const NAME_SEPARATOR: &str = ", ";
const MAX_FEATURING: usize = 3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct MixSource {
    artist: ArtistId,
    name: String,
    cover: Option<CoverArtId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Card {
    pub(super) title: String,
    pub(super) subtitle: String,
    cover: Option<CoverArtId>,
    icon: IconName,
    pub(super) tracks: Vec<Track>,
}

#[derive(Debug, Clone)]
pub(super) struct Mix {
    pub(super) source: MixSource,
    pub(super) card: Card,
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

pub(super) fn daily_card(mix: DailyMix) -> Card {
    let by_artist = mix.tracks.iter().filter(|track| {
        track
            .artists
            .artists
            .iter()
            .any(|artist| artist.name == mix.artist)
    });
    let cover = by_artist
        .chain(&mix.tracks)
        .find_map(|track| track.cover_art.clone());
    Card {
        title: mix_title(&mix.artist),
        subtitle: with_names(mix.featuring.iter().map(String::as_str)),
        cover,
        icon: IconName::Artist,
        tracks: mix.tracks,
    }
}

pub(super) fn on_repeat_card(tracks: Vec<Track>) -> Option<Card> {
    (!tracks.is_empty()).then(|| Card {
        title: ON_REPEAT_TITLE.to_owned(),
        subtitle: ON_REPEAT_SUBTITLE.to_owned(),
        cover: tracks.iter().find_map(|track| track.cover_art.clone()),
        icon: IconName::Repeat,
        tracks,
    })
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
        card: Card {
            title: mix_title(&source.name),
            subtitle: featuring(&source, &tracks),
            cover: source.cover.clone(),
            icon: IconName::Artist,
            tracks,
        },
        source,
    }))
}

fn featuring(source: &MixSource, tracks: &[Track]) -> String {
    let mut seen = HashSet::new();
    let names = tracks
        .iter()
        .filter_map(|track| track.artists.display.as_deref())
        .filter(|name| *name != source.name)
        .filter(|name| seen.insert(*name));
    with_names(names)
}

fn mix_title(artist: &str) -> String {
    format!("{artist}{MIX_SUFFIX}")
}

fn with_names<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let names: Vec<&str> = names.take(MAX_FEATURING).collect();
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
    let expected = home.expected_cards();
    if expected == 0 {
        home.cards().next()?;
    }
    let cards: Vec<El> = home
        .cards()
        .enumerate()
        .map(|(position, mix)| {
            Tile {
                name: &mix.title,
                subtitle: Cow::Borrowed(&mix.subtitle),
                cover: mix.cover.as_ref().and_then(|art| covers.image(art)),
                placeholder: mix.icon,
                shape: TileShape::Square,
                flight: None,
                play: None,
            }
            .render(
                ctx.tile_width,
                &ctx.tiles(),
                move |shell: &mut Shell, _: &mut Tx| shell.play_mix(position),
            )
            .key(format!("{CARD_PREFIX}-{position}"))
        })
        .chain((0..expected).map(|position| coming_card(position, ctx)))
        .collect();
    let ids: HashSet<CoverArtId> = home.cards().filter_map(|mix| mix.cover.clone()).collect();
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

fn coming_card(position: usize, ctx: &RowContext<'_>) -> El {
    Tile {
        name: COMING_TEXT,
        subtitle: Cow::Borrowed(COMING_TEXT),
        cover: None,
        placeholder: IconName::Artist,
        shape: TileShape::Square,
        flight: None,
        play: None,
    }
    .render(ctx.tile_width, &ctx.tiles(), |_: &mut Shell, _: &mut Tx| {})
    .key(format!("{CARD_PREFIX}-{position}"))
}
