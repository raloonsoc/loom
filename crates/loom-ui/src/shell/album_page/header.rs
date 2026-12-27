use loom_domain::{ExplicitStatus, Rating};
use loom_subsonic::StarTarget;
use rune::{Color, Cursor, El, Spring, SurfaceFit, Tx, col, icon, row, text};

use super::menus::album_more_button;
use super::{AlbumPage, LoadedAlbum, SUMMARY_SEPARATOR};
use crate::shell::Shell;
use crate::shell::annotation_sync::{favorite_label, heart_icon};
use crate::shell::artist_links;
use crate::shell::cover_flight::{CoverFlight, flying};
use crate::shell::library::{Browser, PageId};
use crate::theme::{FOCUS_RING_WIDTH, gpui_scaled_text_style, gpui_text_style};
use crate::visual::button_press;
use crate::visual::{rating_stars, shadow_layer};
use crate::{ActiveTheme, IconName, Palette, TileShape, render_cover};

const COVER_KEY: &str = "album-cover";
pub(in crate::shell) const PLAY_ID: &str = "album-play";
pub(in crate::shell) const SHUFFLE_ID: &str = "album-shuffle";
pub(in crate::shell) const ALBUM_HEART_ID: &str = "album-heart";
const ALBUM_RATING_ID: &str = "album-rating";
pub(in crate::shell) const ARTIST_AVATAR_ID: &str = "album-artist-avatar";
pub(in crate::shell) const ARTIST_LINK_ID: &str = "album-artist-link";
const EXPLICIT_BADGE: &str = "E";
pub(in crate::shell) const EXPLICIT_BADGE_ID: &str = "album-explicit";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";

const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 32.0;
pub(super) const COVER_SIZE: f32 = 196.0;
const COVER_RADIUS: f32 = 10.0;
const PLACEHOLDER_ICON_SIZE: f32 = 40.0;
const EYEBROW_SIZE: f32 = 11.0;
const EYEBROW_WEIGHT: f32 = 500.0;
const BADGE_GAP: f32 = 6.0;
const BADGE_PADDING_X: f32 = 4.0;
const BADGE_RADIUS: f32 = 3.0;
const TITLE_SIZE: f32 = 40.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUMMARY_SIZE: f32 = 15.0;
const SUMMARY_WEIGHT: f32 = 400.0;
const ARTIST_WEIGHT: f32 = 500.0;
const INFO_GAP: f32 = 8.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;
const AVATAR_SIZE: f32 = 22.0;
const AVATAR_GAP: f32 = 8.0;
const RATING_STAR_SIZE: f32 = 16.0;
const RATING_GAP: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 32.0;
const BUTTON_PADDING_X: f32 = 10.0;
const BUTTON_GAP: f32 = 8.0;
const BUTTON_RADIUS: f32 = 6.0;
const BUTTON_BORDER: f32 = 1.0;
const BUTTON_ICON_SIZE: f32 = 16.0;
const BUTTON_TEXT_SIZE: f32 = 14.0;
const BUTTON_TEXT_WEIGHT: f32 = 400.0;
const BUTTON_LINE_HEIGHT_FACTOR: f32 = 1.25;
const SHADOW_INK: f32 = 0.1;
const SHADOW_WIDE_Y: f32 = 10.0;
const SHADOW_WIDE_SIGMA: f32 = 15.0;
const SHADOW_WIDE_SPREAD: f32 = -3.0;
const SHADOW_NEAR_Y: f32 = 4.0;
const SHADOW_NEAR_SIGMA: f32 = 6.0;
const SHADOW_NEAR_SPREAD: f32 = -4.0;
const OUTLINE_HOVER_ALPHA: f32 = 0.5;
const OUTLINE_ACTIVE_ALPHA: f32 = 0.7;

#[cfg(test)]
pub(super) fn album_star_id(star: Rating) -> String {
    format!("{ALBUM_RATING_ID}/rating-{}", u8::from(star))
}

pub(super) fn render_arriving(
    browser: &Browser,
    flight: &CoverFlight,
    key: Option<&str>,
    palette: &Palette,
) -> El {
    let cover = flight
        .cover
        .as_ref()
        .and_then(|id| browser.covers.image(id));
    header_row(cover_frame(cover, key, palette))
}

fn header_row(cover: El) -> El {
    row()
        .w_full()
        .items_end()
        .gap(HEADER_GAP)
        .pb(HEADER_BOTTOM)
        .child(cover)
}

pub(super) fn render(
    browser: &Browser,
    page: &AlbumPage,
    album: &LoadedAlbum,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let cover = album
        .cover_art
        .as_ref()
        .and_then(|id| browser.covers.image(id))
        .or_else(|| {
            let id = page.flight.as_ref()?.cover.as_ref()?;
            browser.covers.image(id)
        });
    header_row(cover_frame(cover, page.flight_key(), palette)).child(
        col()
            .grow(1.0)
            .min_w(0.0)
            .items_start()
            .gap(INFO_GAP)
            .child(eyebrow_row(album, palette, scale))
            .child(
                text(album.title.clone())
                    .max_w_full()
                    .truncate()
                    .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                    .color(palette.text.into()),
            )
            .child(render_info(browser, album, palette, scale))
            .child(render_actions(browser, page.id, album, theme, scale)),
    )
}

fn cover_frame(cover: Option<&rune::Image>, flight: Option<&str>, palette: &Palette) -> El {
    let shadow = Color::BLACK.alpha(SHADOW_INK);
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
    let frame = match flight {
        Some(flight) => flying(frame, flight),
        None => frame,
    };
    match cover {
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

fn eyebrow_row(album: &LoadedAlbum, palette: &Palette, scale: f32) -> El {
    let mut eyebrow = row().items_center().gap(BADGE_GAP).child(
        text(album.eyebrow.clone())
            .wrap()
            .font(gpui_text_style(EYEBROW_SIZE, EYEBROW_WEIGHT, scale))
            .color(palette.muted_text.into()),
    );
    if album.album.metadata.explicit_status == ExplicitStatus::Explicit {
        eyebrow = eyebrow.child(
            row()
                .key(EXPLICIT_BADGE_ID)
                .px(BADGE_PADDING_X)
                .radius(BADGE_RADIUS)
                .fill(palette.icon_surface.into())
                .motion(Spring::NONE)
                .child(
                    text(EXPLICIT_BADGE)
                        .font(gpui_text_style(EYEBROW_SIZE, TITLE_WEIGHT, scale))
                        .color(palette.text.into()),
                ),
        );
    }
    eyebrow
}

fn render_info(browser: &Browser, album: &LoadedAlbum, palette: &Palette, scale: f32) -> El {
    let mut info = row().items_center().max_w_full();
    if let Some(avatar) = album
        .artist_cover
        .as_ref()
        .and_then(|id| browser.covers.image(id))
    {
        info = info.child(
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
        info = info
            .child(artist_links::render(
                &album.album.artists,
                ARTIST_LINK_ID,
                SUMMARY_SIZE,
                ARTIST_WEIGHT,
                palette.text,
                scale,
            ))
            .child(
                text(SUMMARY_SEPARATOR)
                    .shrink_by(0.0)
                    .font(gpui_text_style(SUMMARY_SIZE, SUMMARY_WEIGHT, scale))
                    .color(palette.muted_text.into()),
            );
    }
    info.child(
        text(album.details.clone())
            .min_w(0.0)
            .shrink_by(1.0)
            .wrap()
            .font(gpui_text_style(SUMMARY_SIZE, SUMMARY_WEIGHT, scale))
            .color(palette.muted_text.into()),
    )
}

fn render_actions(
    browser: &Browser,
    page: PageId,
    album: &LoadedAlbum,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let owner = browser.id;
    let album_id = album.album.id.clone();
    let fallback_favorite = album.album.favorite;
    let fallback_rating = album.album.rating;
    let favorite = browser
        .annotations
        .favorite_for(&StarTarget::Album(album_id.clone()), fallback_favorite);
    let rating = browser
        .annotations
        .rating_for(&StarTarget::Album(album_id.clone()), fallback_rating);
    let play = solid_button(
        PLAY_ID,
        IconName::Play,
        Some(PLAY_LABEL),
        theme,
        scale,
        move |shell: &mut Shell, _: &mut Tx| shell.play_album_from(owner, page, 0),
    );
    let shuffle = outline_button(
        SHUFFLE_ID,
        IconName::Shuffle,
        Some(SHUFFLE_LABEL),
        theme,
        scale,
        move |shell: &mut Shell, _: &mut Tx| shell.shuffle_album(owner, page),
    );
    let heart_id = album_id.clone();
    let heart = outline_button(
        ALBUM_HEART_ID,
        heart_icon(favorite),
        None,
        theme,
        scale,
        move |shell: &mut Shell, _: &mut Tx| {
            shell.toggle_album_favorite(owner, heart_id.clone(), fallback_favorite);
        },
    )
    .label(favorite_label(favorite))
    .help(favorite_label(favorite));
    let stars = rating_stars::<Shell>(
        ALBUM_RATING_ID,
        rating,
        RATING_STAR_SIZE,
        palette,
        move |shell: &mut Shell, rating: Rating, _: &mut Tx| {
            shell.rate_album(owner, album_id.clone(), fallback_rating, rating);
        },
    );
    row()
        .pt(ACTIONS_TOP)
        .items_center()
        .gap(ACTIONS_GAP)
        .child(play)
        .child(shuffle)
        .child(heart)
        .child(album_more_button(&album.album, palette))
        .child(row().pl(RATING_GAP).child(stars))
}

fn solid_button(
    key: &'static str,
    glyph: IconName,
    label: Option<&'static str>,
    theme: &ActiveTheme,
    scale: f32,
    on_press: impl Fn(&mut Shell, &mut Tx) + 'static,
) -> El {
    let colors = theme.button_colors();
    let text_style = gpui_scaled_text_style(
        BUTTON_TEXT_SIZE,
        BUTTON_TEXT_WEIGHT,
        BUTTON_LINE_HEIGHT_FACTOR,
        scale,
    );
    let button = row()
        .key(key)
        .h(BUTTON_HEIGHT)
        .px(BUTTON_PADDING_X)
        .gap(BUTTON_GAP)
        .items_center()
        .justify_center()
        .radius(BUTTON_RADIUS)
        .fill(colors.base.into())
        .hover_fill(colors.hover.into())
        .press_fill(colors.active.into())
        .cursor(Cursor::Default)
        .motion(Spring::NONE)
        .on_press(on_press)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .role("button")
        .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(colors.label.into()));
    let button = button_press(button);
    match label {
        Some(label) => button.label(label).child(
            text(label)
                .truncate()
                .font(text_style)
                .color(colors.label.into()),
        ),
        None => button,
    }
}

fn outline_button(
    key: &'static str,
    glyph: IconName,
    label: Option<&'static str>,
    theme: &ActiveTheme,
    scale: f32,
    on_press: impl Fn(&mut Shell, &mut Tx) + 'static,
) -> El {
    let colors = theme.input_colors();
    let hover = crate::Rgba {
        a: colors.border.a * OUTLINE_HOVER_ALPHA,
        ..colors.border
    };
    let active = crate::Rgba {
        a: colors.border.a * OUTLINE_ACTIVE_ALPHA,
        ..colors.border
    };
    let text_style = gpui_scaled_text_style(
        BUTTON_TEXT_SIZE,
        BUTTON_TEXT_WEIGHT,
        BUTTON_LINE_HEIGHT_FACTOR,
        scale,
    );
    let button = row()
        .key(key)
        .shrink_by(0.0)
        .center()
        .radius(BUTTON_RADIUS)
        .border_layout()
        .border(BUTTON_BORDER, colors.border.into())
        .fill(colors.background.into())
        .hover_fill(hover.into())
        .press_fill(active.into())
        .color(colors.foreground.into())
        .cursor(Cursor::Default)
        .motion(Spring::NONE)
        .on_press(on_press)
        .focusable(true)
        .keyboard_focus_only()
        .preserve_focus_on_press(true)
        .tab_always(true)
        .press_on_return()
        .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
        .role("button")
        .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(colors.foreground.into()));
    let button = button_press(button);
    match label {
        Some(label) => button
            .h(BUTTON_HEIGHT)
            .px(BUTTON_PADDING_X)
            .gap(BUTTON_GAP)
            .label(label)
            .child(
                text(label)
                    .truncate()
                    .font(text_style)
                    .color(colors.foreground.into()),
            ),
        None => button.size(BUTTON_HEIGHT, BUTTON_HEIGHT),
    }
}
