use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use loom_domain::{CoverArtId, Playlist, PlaylistDetail, PlaylistId, Track};
use loom_subsonic::SubsonicError;
use rune::{El, SurfaceFit, col, row};

use super::Shell;
use super::cover_thumb::thumbnail;
use super::known_pages::{KnownPlaylist, PlaylistSource};
use super::library::PageId;
use super::playlists::Playlists;
use crate::background::Change;
use crate::{IconName, Palette};

const MOSAIC_TASK: &str = "loom-playlist-mosaic";
pub(super) const TILE_KEY_PREFIX: &str = "playlist-cover-tile";
pub(super) const TILES: usize = 4;
const COLUMNS: usize = 2;
const HALF: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Mosaic {
    covers: Vec<CoverArtId>,
    track_count: u32,
    duration: Duration,
}

impl Mosaic {
    pub(super) fn new(playlist: &Playlist, tracks: &[Track]) -> Self {
        Self {
            covers: shown_covers(tracks),
            track_count: playlist.track_count,
            duration: playlist.duration,
        }
    }

    fn known(playlist: &Playlist, songs: &[Arc<Track>]) -> Self {
        Self {
            covers: shown_covers(songs.iter().map(AsRef::as_ref)),
            track_count: u32::try_from(songs.len()).unwrap_or(u32::MAX),
            duration: playlist.duration,
        }
    }

    fn belongs_to(&self, playlist: &Playlist) -> bool {
        self.track_count == playlist.track_count && self.duration == playlist.duration
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.covers.is_empty()
    }

    pub(super) fn covers(&self) -> &[CoverArtId] {
        &self.covers
    }
}

pub(super) fn shown_covers<'a>(tracks: impl IntoIterator<Item = &'a Track>) -> Vec<CoverArtId> {
    let mut covers = mosaic_covers(tracks);
    if covers.len() < TILES {
        covers.truncate(1);
    }
    covers
}

pub(super) fn mosaic_covers<'a>(tracks: impl IntoIterator<Item = &'a Track>) -> Vec<CoverArtId> {
    let mut covers = Vec::with_capacity(TILES);
    for cover in tracks
        .into_iter()
        .filter_map(|track| track.cover_art.as_ref())
    {
        if !covers.contains(cover) {
            covers.push(cover.clone());
        }
        if covers.len() == TILES {
            return covers;
        }
    }
    covers
}

pub(super) fn render(
    shell: &Shell,
    covers: &[CoverArtId],
    size: f32,
    radius: f32,
    palette: &Palette,
) -> El {
    if covers.len() < TILES {
        return thumbnail(shell, covers.first(), IconName::Playlist, size, palette);
    }
    col()
        .size(size, size)
        .shrink_by(0.0)
        .children(
            covers[..TILES]
                .chunks(COLUMNS)
                .enumerate()
                .map(|(line, covers)| {
                    row().children(covers.iter().enumerate().map(|(column, cover)| {
                        tile(
                            shell,
                            cover,
                            line * COLUMNS + column,
                            size * HALF,
                            radius,
                            palette,
                        )
                    }))
                }),
        )
}

fn quadrant_radii(position: usize, radius: f32) -> [f32; 4] {
    match position {
        0 => [radius, 0.0, 0.0, 0.0],
        1 => [0.0, radius, 0.0, 0.0],
        2 => [0.0, 0.0, 0.0, radius],
        _ => [0.0, 0.0, radius, 0.0],
    }
}

fn tile(
    shell: &Shell,
    id: &CoverArtId,
    position: usize,
    size: f32,
    radius: f32,
    palette: &Palette,
) -> El {
    let radii = quadrant_radii(position, radius);
    let tile = row()
        .key(format!("{TILE_KEY_PREFIX}-{position}-{}", id.as_ref()))
        .size(size, size)
        .shrink_by(0.0)
        .corners(radii)
        .clip_corners(radii)
        .fill(palette.icon_surface.into());
    if let Some(image) = shell.browser().and_then(|browser| browser.covers.image(id)) {
        return tile.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    tile
}

impl Playlists {
    pub(super) fn show_known_mosaics(
        &mut self,
        known: &HashMap<PlaylistId, KnownPlaylist>,
    ) -> Change {
        let before = self.mosaics.len();
        for playlist in &self.entries {
            if playlist.cover_art.is_none()
                && let Some(known) = known.get(&playlist.id)
            {
                self.mosaics
                    .entry(playlist.id.clone())
                    .or_insert_with(|| Mosaic::known(playlist, &known.songs));
            }
        }
        if self.mosaics.len() == before {
            Change::Silent
        } else {
            Change::Visible
        }
    }
}

impl Shell {
    pub(super) fn load_next_mosaic(&mut self, owner: PageId) {
        let Some((playlist, source)) = self.browser_owned(owner).and_then(|browser| {
            let playlists = &browser.playlists;
            let playlist = playlists.entries.iter().find(|playlist| {
                playlist.cover_art.is_none()
                    && playlist.track_count > 0
                    && playlists
                        .mosaics
                        .get(&playlist.id)
                        .is_none_or(|mosaic| !mosaic.belongs_to(playlist))
            })?;
            Some((playlist.clone(), PlaylistSource::from(browser)))
        }) else {
            return;
        };
        let wanted = playlist.id.clone();
        let result = self.background.run(
            MOSAIC_TASK,
            move || source.read(&wanted),
            move |shell, result, _| shell.finish_mosaic(owner, &playlist, result),
        );
        let task = result
            .inspect_err(|error| tracing::warn!(%error, "could not read the covers of a playlist"))
            .ok();
        if let Some(browser) = self.browser_owned_mut(owner) {
            browser.playlists.reading = task;
        }
    }

    fn finish_mosaic(
        &mut self,
        owner: PageId,
        playlist: &Playlist,
        result: Result<(PlaylistDetail, KnownPlaylist), SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let mut songs = None;
        let tracks = match result {
            Ok((detail, known)) => {
                songs = Some(known.songs.clone());
                browser.known.keep_playlist(playlist.id.clone(), known);
                detail.tracks
            }
            Err(error) => {
                tracing::warn!(%error, "the server did not give the songs of a playlist");
                Vec::new()
            }
        };
        browser
            .playlists
            .mosaics
            .insert(playlist.id.clone(), Mosaic::new(playlist, &tracks));
        if let Some(songs) = songs {
            let id = playlist.id.clone();
            self.keep(owner, move |kept| kept.keep_playlist_songs(&id, &songs));
        }
        self.load_next_mosaic(owner);
        Change::Visible
    }
}
