use std::collections::HashSet;
use std::path::PathBuf;

use loom_domain::{CoverArtId, PlaylistId};
use rune::{Cursor, El, FileDialogOptions, Spring, Tx, col, text};

use super::{LoadedPlaylist, PlaylistPage, PlaylistState};
use crate::ActiveTheme;
use crate::ContrastLevel;
use crate::CoverArea;
use crate::IconName;
use crate::PageId;
use crate::shell::Shell;
use crate::shell::ambience::PageCover;
use crate::shell::cover_thumb::{cover_image, cover_key, thumbnail};
use crate::shell::page_header::raised;
use crate::shell::playlist_mosaic::{self, shown_covers};
use crate::theme::{WHITE, gpui_text_style, hex};
use crate::visual::surface_press;

pub(super) const COVER_ID: &str = "playlist-cover";
pub(super) const COVER_AREA: &str = "playlist-cover";
const ART_KEY_PREFIX: &str = "playlist-cover-art";
const CHOOSE_PHOTO_LABEL: &str = "Choose photo";
const CHOOSE_PHOTO_PROMPT: &str = "Choose a playlist photo";

pub(super) const COVER_SIZE: f32 = 220.0;
const COVER_RADIUS: f32 = 22.0;
const OVERLAY_TEXT_SIZE: f32 = 13.0;
const OVERLAY_BACKGROUND: u32 = 0x0000_0099;
const OVERLAY_BACKGROUND_INCREASED: u32 = 0x0000_00cc;
const OVERLAY_TEXT_WEIGHT: f32 = 400.0;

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
        shown_covers(page.tracks.tracks())
    };
    let art = if let Some(image) = custom {
        cover_image(image, IconName::Playlist, COVER_SIZE, palette)
    } else if let Some(id) = loaded.playlist.cover_art.as_ref() {
        thumbnail(shell, Some(id), IconName::Playlist, COVER_SIZE, palette)
    } else {
        playlist_mosaic::render(shell, &covers, COVER_SIZE, COVER_RADIUS, palette)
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
    let art = picture.child(art.radius(COVER_RADIUS));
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
    let mut cover = raised(col(), palette)
        .key(COVER_ID)
        .size(COVER_SIZE, COVER_SIZE)
        .shrink_by(0.0)
        .radius(COVER_RADIUS)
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

impl Shell {
    pub(in crate::shell) fn choose_playlist_photo(
        owner: PageId,
        playlist: PlaylistId,
        tx: &mut Tx,
    ) {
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

    pub(in crate::shell) fn remove_playlist_photo(&mut self) {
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
