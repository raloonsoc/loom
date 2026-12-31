use loom_domain::ExplicitStatus;
use rune::{El, Spring, col, row, text};

mod actions;
mod cover;
mod title_size;

#[cfg(test)]
pub(super) use actions::album_star_id;
#[cfg(test)]
pub(in crate::shell) use actions::{ALBUM_HEART_ID, PLAY_ID, SHUFFLE_ID};
#[cfg(test)]
pub(super) use cover::{COVER_KEY, shown_cover};
pub(super) use cover::{COVER_SIZE, dissolving};

use self::actions::ACTIONS_HEIGHT;
use self::title_size::{MAX_LINES, TitleSize};
use super::{AlbumPage, LoadedAlbum, SUMMARY_SEPARATOR};
use crate::shell::artist_links;
use crate::shell::library::Browser;
use crate::shell::title_bar::TITLE_BAR_HEIGHT;
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, IconName, Palette, TileShape, render_cover};

pub(super) const TITLE_ID: &str = "album-title";
pub(in crate::shell) const ARTIST_AVATAR_ID: &str = "album-artist-avatar";
pub(in crate::shell) const ARTIST_LINK_ID: &str = "album-artist-link";
pub(in crate::shell) const EXPLICIT_BADGE_ID: &str = "album-explicit";
const EXPLICIT_BADGE: &str = "E";

pub(super) const PICTURED_HEIGHT: f32 = 368.0;
const HEADER_BOTTOM: f32 = 24.0;
const HEADER_LEFT: f32 = 8.0;
const TITLE_WIDTH: f32 = 620.0;
const COVER_GAP: f32 = 28.0;
const SUMMARY_SIZE: f32 = 15.0;
const SUMMARY_WEIGHT: f32 = 400.0;
const SUMMARY_TOP: f32 = 14.0;
const SUMMARY_BOTTOM: f32 = 20.0;
const SUMMARY_HEIGHT: f32 = 48.0;
const ARTIST_WEIGHT: f32 = 600.0;
const AVATAR_SIZE: f32 = 28.0;
const AVATAR_GAP: f32 = 9.0;
const BADGE_SIZE: f32 = 11.0;
const BADGE_WEIGHT: f32 = 700.0;
const BADGE_GAP: f32 = 6.0;
const BADGE_PADDING_X: f32 = 4.0;
const BADGE_RADIUS: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Backing {
    Picture,
    Page,
}

pub(super) fn title_top(title: &str, room: f32, scale: f32) -> f32 {
    let below = SUMMARY_TOP + SUMMARY_HEIGHT + SUMMARY_BOTTOM + ACTIONS_HEIGHT + HEADER_BOTTOM;
    let title = TitleSize::fitting(title, title_width(room)).height(scale);
    (TITLE_BAR_HEIGHT + PICTURED_HEIGHT - below - title).max(TITLE_BAR_HEIGHT)
}

fn title_width(room: f32) -> f32 {
    (room - HEADER_LEFT).min(TITLE_WIDTH)
}

pub(super) fn frame(backing: Backing, content: El) -> El {
    let frame = col().w_full().pl(HEADER_LEFT).pb(HEADER_BOTTOM);
    match backing {
        Backing::Picture => frame.min_h(PICTURED_HEIGHT).justify_end(),
        Backing::Page => frame,
    }
    .child(content)
}

pub(super) fn arriving(
    browser: &Browser,
    page: &AlbumPage,
    backing: Backing,
    palette: &Palette,
    status: El,
) -> El {
    let content = match framed_cover(browser, page, backing, palette) {
        Some(cover) => col().w_full().gap(COVER_GAP).child(cover).child(status),
        None => status,
    };
    frame(backing, content)
}

fn framed_cover(
    browser: &Browser,
    page: &AlbumPage,
    backing: Backing,
    palette: &Palette,
) -> Option<El> {
    (backing == Backing::Page && page.cover_art().is_some())
        .then(|| cover::framed(browser, page, palette))
}

pub(super) fn render(
    browser: &Browser,
    page: &AlbumPage,
    album: &LoadedAlbum,
    backing: Backing,
    room: f32,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let cover = framed_cover(browser, page, backing, palette);
    let room = if cover.is_some() {
        room - COVER_SIZE - COVER_GAP
    } else {
        room
    };
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .items_start()
        .child(title(&album.title, room, palette, scale))
        .child(summary(browser, album, palette, scale))
        .child(actions::render(browser, page.id, album, theme, scale));
    let content = row()
        .w_full()
        .items_end()
        .gap(COVER_GAP)
        .children(cover)
        .child(words);
    frame(backing, content)
}

fn title(title: &str, room: f32, palette: &Palette, scale: f32) -> El {
    let size = TitleSize::fitting(title, title_width(room));
    text(title.to_owned())
        .key(TITLE_ID)
        .max_w(size.width)
        .wrap()
        .max_lines(MAX_LINES)
        .help_when_truncated(title)
        .font(size.style(scale))
        .color(palette.text.into())
}

fn explicit_badge(palette: &Palette, scale: f32) -> El {
    row()
        .key(EXPLICIT_BADGE_ID)
        .shrink_by(0.0)
        .mr(BADGE_GAP)
        .px(BADGE_PADDING_X)
        .radius(BADGE_RADIUS)
        .fill(palette.icon_surface.into())
        .motion(Spring::NONE)
        .child(
            text(EXPLICIT_BADGE)
                .font(gpui_text_style(BADGE_SIZE, BADGE_WEIGHT, scale))
                .color(palette.text.into()),
        )
}

fn summary(browser: &Browser, album: &LoadedAlbum, palette: &Palette, scale: f32) -> El {
    let style = gpui_text_style(SUMMARY_SIZE, SUMMARY_WEIGHT, scale);
    let mut line = row()
        .items_center()
        .max_w_full()
        .min_h(AVATAR_SIZE)
        .mt(SUMMARY_TOP)
        .mb(SUMMARY_BOTTOM);
    if let Some(avatar) = album
        .artist_cover
        .as_ref()
        .and_then(|id| browser.covers.image(id))
    {
        line = line.child(
            render_cover(
                Some(avatar),
                IconName::Artist,
                AVATAR_SIZE,
                TileShape::Round,
                palette,
            )
            .key(ARTIST_AVATAR_ID)
            .mr(AVATAR_GAP),
        );
    }
    if album.album.artists.display.is_some() {
        line = line
            .child(artist_links::render(
                &album.album.artists,
                ARTIST_LINK_ID,
                SUMMARY_SIZE,
                ARTIST_WEIGHT,
                palette.text,
                palette,
                scale,
            ))
            .child(
                text(SUMMARY_SEPARATOR)
                    .shrink_by(0.0)
                    .font(style)
                    .color(palette.muted_text.into()),
            );
    }
    if album.album.metadata.explicit_status == ExplicitStatus::Explicit {
        line = line.child(explicit_badge(palette, scale));
    }
    line.child(
        text(album.details.clone())
            .min_w(0.0)
            .shrink_by(1.0)
            .wrap()
            .font(style)
            .color(palette.muted_text.into()),
    )
}
