use std::collections::HashSet;
use std::path::PathBuf;

use loom_domain::{CoverArtId, PlaylistId, Track};
use rune::{Cursor, El, FileDialogOptions, Spring, SurfaceFit, Tx, col, row, text};

use super::{LoadedPlaylist, PlaylistPage, PlaylistState};
use crate::ActiveTheme;
use crate::ContrastLevel;
use crate::CoverArea;
use crate::IconName;
use crate::PageId;
use crate::Palette;
use crate::shell::Shell;
use crate::shell::ambience::PageCover;
use crate::shell::cover_thumb::{cover_image, cover_key, thumbnail};
use crate::shell::playlist_button::{Look, Variant, button};
use crate::theme::{WHITE, gpui_text_style, hex};
use crate::visual::surface_press;

pub(super) const COVER_ID: &str = "playlist-cover";
pub(super) const REMOVE_PHOTO_ID: &str = "playlist-remove-photo";
pub(super) const COVER_AREA: &str = "playlist-cover";
const ART_KEY_PREFIX: &str = "playlist-cover-art";
const CHOOSE_PHOTO_LABEL: &str = "Choose photo";
const CHOOSE_PHOTO_PROMPT: &str = "Choose a playlist photo";
const REMOVE_PHOTO_LABEL: &str = "Remove photo";
const MOSAIC_TILES: usize = 4;
const MOSAIC_COLUMNS: usize = 2;

const COVER_SIZE: f32 = 160.0;
const TILE_SIZE: f32 = COVER_SIZE / 2.0;
const COVER_RADIUS: f32 = 8.0;
const OVERLAY_TEXT_SIZE: f32 = 13.0;
const OVERLAY_BACKGROUND: u32 = 0x0000_0099;
const OVERLAY_BACKGROUND_INCREASED: u32 = 0x0000_00cc;
const OVERLAY_TEXT_WEIGHT: f32 = 400.0;
const TILE_KEY_PREFIX: &str = "playlist-cover-tile";

pub(super) fn mosaic_covers(tracks: &[Track]) -> Vec<CoverArtId> {
    let mut covers = Vec::with_capacity(MOSAIC_TILES);
    for cover in tracks.iter().filter_map(|track| track.cover_art.as_ref()) {
        if !covers.contains(cover) {
            covers.push(cover.clone());
        }
        if covers.len() == MOSAIC_TILES {
            return covers;
        }
    }
    covers
}

impl PlaylistPage {
    pub(in crate::shell) fn page_cover<'a>(&'a self, shell: &'a Shell) -> PageCover<'a> {
        let photo = shell
            .custom_covers
            .as_ref()
            .and_then(|covers| covers.image(&self.playlist));
        match (photo, &self.state) {
            (Some(photo), _) => PageCover::Photo(photo),
            (None, PlaylistState::Loading) => PageCover::Arriving,
            (None, PlaylistState::Failed) => PageCover::Without,
            (None, PlaylistState::Ready(loaded)) => self.lead_cover(loaded).into(),
        }
    }

    fn lead_cover<'a>(&'a self, loaded: &'a LoadedPlaylist) -> Option<&'a CoverArtId> {
        loaded.playlist.cover_art.as_ref().or_else(|| {
            self.tracks
                .tracks()
                .iter()
                .find_map(|track| track.cover_art.as_ref())
        })
    }
}

pub(super) fn cover_art(
    shell: &Shell,
    page: &PlaylistPage,
    loaded: &LoadedPlaylist,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let custom = shell
        .custom_covers
        .as_ref()
        .and_then(|covers| covers.image(&page.playlist));
    let covers = if custom.is_some() {
        Vec::new()
    } else if let Some(id) = loaded.playlist.cover_art.clone() {
        vec![id]
    } else {
        let track_covers = mosaic_covers(page.tracks.tracks());
        if track_covers.len() < MOSAIC_TILES {
            track_covers.into_iter().take(1).collect()
        } else {
            track_covers
        }
    };
    let art = if let Some(image) = custom {
        cover_image(image, IconName::Playlist, COVER_SIZE, palette)
    } else if let Some(id) = loaded.playlist.cover_art.as_ref() {
        thumbnail(shell, Some(id), IconName::Playlist, COVER_SIZE, palette)
    } else {
        render_mosaic(shell, page, palette)
    };
    let owner = shell.browser().map(|browser| browser.id);
    let page_id = page.id;
    let area = CoverArea::owned(COVER_AREA, page_id.value());
    let visible: HashSet<CoverArtId> = covers.iter().cloned().collect();
    let mut picture = col()
        .key(format!("{ART_KEY_PREFIX}-{}", cover_key(&covers)))
        .size(COVER_SIZE, COVER_SIZE)
        .shrink_by(0.0);
    if let Some(owner) = owner {
        let shown = visible.clone();
        let lead = covers.first().cloned();
        picture = picture
            .on_mount(move |shell: &mut Shell, _| {
                show_cover_area(shell, owner, page_id, area, shown.clone(), lead.as_ref());
            })
            .on_unmount(move |shell: &mut Shell, _| hide_cover_area(shell, owner, area));
    }
    let art = picture.child(art);
    let request = page.playlist.clone();
    let (overlay_background, overlay_text) = match palette.contrast {
        ContrastLevel::Standard => (hex(OVERLAY_BACKGROUND), WHITE),
        ContrastLevel::Increased => (hex(OVERLAY_BACKGROUND_INCREASED), WHITE),
        ContrastLevel::Theme(theme) => (theme.window, theme.text),
    };
    let playlist = page.playlist.clone();
    let overlay = col()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .items_center()
        .justify_center()
        .radius(COVER_RADIUS)
        .fill(overlay_background.into())
        .group_opacity(0.0, 1.0)
        .motion(Spring::NONE)
        .child(
            text(CHOOSE_PHOTO_LABEL)
                .font(gpui_text_style(
                    OVERLAY_TEXT_SIZE,
                    OVERLAY_TEXT_WEIGHT,
                    scale,
                ))
                .color(overlay_text.into()),
        );
    let mut cover = col()
        .key(COVER_ID)
        .size(COVER_SIZE, COVER_SIZE)
        .shrink_by(0.0)
        .on_mount(move |shell: &mut Shell, _| shell.request_playlist_cover(&request))
        .child(art);
    if let (Some(owner), true) = (owner, shell.custom_covers.is_some()) {
        cover = surface_press(cover)
            .hover_group_pointer()
            .cursor(Cursor::Pointer)
            .motion(Spring::NONE)
            .on_press(move |_: &mut Shell, tx: &mut Tx| {
                Shell::choose_playlist_photo(owner, playlist.clone(), tx);
            })
            .child(overlay);
    }
    cover
}

fn render_mosaic(shell: &Shell, page: &PlaylistPage, palette: &Palette) -> El {
    let covers = mosaic_covers(page.tracks.tracks());
    if covers.len() < MOSAIC_TILES {
        return thumbnail(
            shell,
            covers.first(),
            IconName::Playlist,
            COVER_SIZE,
            palette,
        );
    }
    let mut grid = col().size(COVER_SIZE, COVER_SIZE).shrink_by(0.0);
    for row_index in 0..MOSAIC_TILES / MOSAIC_COLUMNS {
        let mut tile_row = row();
        for column_index in 0..MOSAIC_COLUMNS {
            let position = row_index * MOSAIC_COLUMNS + column_index;
            let radii = quadrant_radii(position);
            tile_row = tile_row.child(mosaic_tile(
                shell,
                &covers[position],
                position,
                radii,
                TILE_SIZE,
                palette,
            ));
        }
        grid = grid.child(tile_row);
    }
    grid
}

fn quadrant_radii(position: usize) -> [f32; 4] {
    let radius = COVER_RADIUS;
    match position {
        0 => [radius, 0.0, 0.0, 0.0],
        1 => [0.0, radius, 0.0, 0.0],
        2 => [0.0, 0.0, 0.0, radius],
        _ => [0.0, 0.0, radius, 0.0],
    }
}

fn mosaic_tile(
    shell: &Shell,
    id: &CoverArtId,
    position: usize,
    radii: [f32; 4],
    tile_size: f32,
    palette: &Palette,
) -> El {
    let tile = row()
        .key(format!("{TILE_KEY_PREFIX}-{position}-{}", id.as_ref()))
        .size(tile_size, tile_size)
        .shrink_by(0.0)
        .corners(radii)
        .clip_corners(radii)
        .fill(palette.icon_surface.into());
    if let Some(image) = shell.browser().and_then(|browser| browser.covers.image(id)) {
        return tile.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    tile
}

fn show_cover_area(
    shell: &mut Shell,
    owner: PageId,
    page_id: PageId,
    area: CoverArea,
    covers: HashSet<CoverArtId>,
    lead: Option<&CoverArtId>,
) {
    let Some(browser) = shell.browser_owned_mut(owner) else {
        return;
    };
    if browser
        .playlist
        .as_ref()
        .is_none_or(|page| page.id != page_id)
    {
        return;
    }
    browser.covers.show(area, covers);
    if let Some(lead) = lead {
        browser.covers.request_colors(lead);
    }
}

fn hide_cover_area(shell: &mut Shell, owner: PageId, area: CoverArea) {
    if let Some(browser) = shell.browser_owned_mut(owner) {
        browser.covers.hide(area);
    }
}

pub(super) fn remove_photo_button(
    shell: &Shell,
    page: &PlaylistPage,
    theme: &ActiveTheme,
    scale: f32,
) -> Option<El> {
    let has_custom = shell
        .custom_covers
        .as_ref()
        .is_some_and(|covers| covers.has_custom(&page.playlist));
    has_custom.then(|| {
        button(
            Look {
                key: REMOVE_PHOTO_ID,
                label: Some(REMOVE_PHOTO_LABEL),
                icon: Some(IconName::Delete),
                variant: Variant::Ghost,
                small: false,
            },
            theme,
            scale,
            |shell: &mut Shell, _: &mut Tx| shell.remove_playlist_photo(),
        )
    })
}

impl Shell {
    pub(super) fn choose_playlist_photo(owner: PageId, playlist: PlaylistId, tx: &mut Tx) {
        let options = FileDialogOptions {
            title: CHOOSE_PHOTO_PROMPT.to_owned(),
            ..FileDialogOptions::default()
        };
        tx.open_file(options, move |shell: &mut Shell, result, _| {
            if shell.browser_owned(owner).is_none() {
                return;
            }
            match result {
                Ok(Some(path)) => shell.choose_playlist_cover(playlist, path),
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "the photo picker failed"),
            }
        });
    }

    pub(super) fn choose_playlist_cover(&mut self, playlist: PlaylistId, path: PathBuf) {
        if let Some(covers) = &mut self.custom_covers {
            covers.choose_file(playlist, path);
        }
        self.flush_cover_rejections();
    }

    #[cfg(test)]
    pub(super) fn apply_playlist_cover(&mut self, playlist: PlaylistId, bytes: Vec<u8>) {
        if let Some(covers) = &mut self.custom_covers {
            covers.apply(playlist, bytes);
        }
        self.flush_cover_rejections();
    }

    pub(super) fn remove_playlist_photo(&mut self) {
        let Some(playlist) = self
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .map(|page| page.playlist.clone())
        else {
            return;
        };
        if let Some(covers) = &mut self.custom_covers {
            covers.reset(&playlist);
        }
        self.flush_cover_rejections();
    }

    fn flush_cover_rejections(&mut self) {
        let rejected: Vec<String> = if let Some(covers) = &mut self.custom_covers {
            covers
                .take_rejections()
                .map(|rejection| rejection.to_string())
                .collect()
        } else {
            Vec::new()
        };
        for message in rejected {
            self.show_notice(message);
        }
    }
}
