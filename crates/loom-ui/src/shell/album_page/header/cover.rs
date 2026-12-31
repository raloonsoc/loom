use rune::{El, Image, Spring, SurfaceFit, el, icon, row};

use super::super::AlbumPage;
use crate::page_picture::PICTURE_HEIGHT;
use crate::shell::cover_flight::flying;
use crate::shell::library::Browser;
use crate::visual::shadow_layer;
use crate::{IconName, Palette};

pub(in crate::shell::album_page) const COVER_KEY: &str = "album-cover";
pub(in crate::shell::album_page) const COVER_SIZE: f32 = 196.0;
const COVER_RADIUS: f32 = 10.0;
const PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const DISSOLVED: f32 = 0.0;
const SHADOW_INK: f32 = 0.1;
const SHADOW_WIDE_Y: f32 = 10.0;
const SHADOW_WIDE_SIGMA: f32 = 15.0;
const SHADOW_WIDE_SPREAD: f32 = -3.0;
const SHADOW_NEAR_Y: f32 = 4.0;
const SHADOW_NEAR_SIGMA: f32 = 6.0;
const SHADOW_NEAR_SPREAD: f32 = -4.0;

pub(in crate::shell::album_page) fn shown_cover<'a>(
    browser: &'a Browser,
    page: &AlbumPage,
) -> Option<&'a Image> {
    page.loaded()
        .and_then(|album| browser.covers.sharpest(album.cover_art.as_ref()?))
        .or_else(|| {
            let id = page.flight.as_ref()?.cover.as_ref()?;
            browser.covers.sharpest(id)
        })
}

pub(in crate::shell::album_page) fn dissolving(
    browser: &Browser,
    page: &AlbumPage,
    left: f32,
) -> Option<El> {
    let flight = page.flight_key()?;
    let image = shown_cover(browser, page)?;
    let cover = el()
        .key(COVER_KEY)
        .pin(Some(left), Some(0.0), Some(0.0), None)
        .h(PICTURE_HEIGHT)
        .clip_x()
        .motion(Spring::NONE)
        .opacity(DISSOLVED)
        .child(
            el().pin(Some(-left), Some(0.0), Some(0.0), Some(0.0))
                .motion(Spring::NONE)
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        );
    Some(flying(cover, flight))
}

pub(super) fn framed(browser: &Browser, page: &AlbumPage, palette: &Palette) -> El {
    let shadow = palette.drop_shadow(SHADOW_INK);
    let frame = row()
        .key(COVER_KEY)
        .size(COVER_SIZE, COVER_SIZE)
        .shrink_by(0.0)
        .center()
        .motion(Spring::NONE)
        .radius(COVER_RADIUS)
        .fill(palette.icon_surface.into())
        .box_shadow(shadow_layer(
            SHADOW_WIDE_Y,
            SHADOW_WIDE_SIGMA,
            SHADOW_WIDE_SPREAD,
            shadow,
        ))
        .box_shadow(shadow_layer(
            SHADOW_NEAR_Y,
            SHADOW_NEAR_SIGMA,
            SHADOW_NEAR_SPREAD,
            shadow,
        ));
    let frame = match page.flight_key() {
        Some(flight) => flying(frame, flight),
        None => frame,
    };
    match shown_cover(browser, page) {
        Some(image) => frame.child(
            row()
                .size(COVER_SIZE, COVER_SIZE)
                .motion(Spring::NONE)
                .radius(COVER_RADIUS)
                .pixels_fit(image.pixels(), SurfaceFit::Fill),
        ),
        None => frame.child(
            icon(IconName::Album.icon(), PLACEHOLDER_ICON_SIZE).color(palette.muted_text.into()),
        ),
    }
}
