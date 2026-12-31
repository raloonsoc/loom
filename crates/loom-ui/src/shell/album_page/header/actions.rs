use loom_domain::Rating;
use loom_subsonic::StarTarget;
use rune::{El, Tx, row};

use super::super::LoadedAlbum;
use super::super::menus::album_more_button;
use crate::shell::Shell;
use crate::shell::annotation_sync::{favorite_label, heart_color, heart_icon};
use crate::shell::library::{Browser, PageId};
use crate::visual::{PillKind, pill_button, rating_stars, round_button};
use crate::{ActiveTheme, IconName};

pub(in crate::shell) const PLAY_ID: &str = "album-play";
pub(in crate::shell) const SHUFFLE_ID: &str = "album-shuffle";
pub(in crate::shell) const ALBUM_HEART_ID: &str = "album-heart";
const ALBUM_RATING_ID: &str = "album-rating";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const ACTIONS_GAP: f32 = 8.0;
pub(super) const ACTIONS_HEIGHT: f32 = 40.0;
const RATING_STAR_SIZE: f32 = 18.0;
const RATING_GAP: f32 = 8.0;

#[cfg(test)]
pub(in crate::shell::album_page) fn album_star_id(star: Rating) -> String {
    format!("{ALBUM_RATING_ID}/rating-{}", u8::from(star))
}

pub(super) fn render(
    browser: &Browser,
    page: PageId,
    album: &LoadedAlbum,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let owner = browser.id;
    let album_id = album.album.id.clone();
    let target = StarTarget::Album(album_id.clone());
    let fallback_favorite = album.album.favorite;
    let fallback_rating = album.album.rating;
    let favorite = browser.annotations.favorite_for(&target, fallback_favorite);
    let rating = browser.annotations.rating_for(&target, fallback_rating);
    let play = pill_button(
        PLAY_ID,
        IconName::Play,
        PLAY_LABEL,
        PillKind::Primary,
        theme,
        scale,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| shell.play_album_from(owner, page, 0));
    let shuffle = pill_button(
        SHUFFLE_ID,
        IconName::Shuffle,
        SHUFFLE_LABEL,
        PillKind::Quiet,
        theme,
        scale,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| shell.shuffle_album(owner, page));
    let heart_id = album_id.clone();
    let heart = round_button(
        ALBUM_HEART_ID,
        ACTIONS_HEIGHT,
        heart_icon(favorite),
        heart_color(favorite, theme),
        favorite_label(favorite),
        theme,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| {
        shell.toggle_album_favorite(owner, heart_id.clone(), fallback_favorite);
    });
    let stars = rating_stars::<Shell>(
        ALBUM_RATING_ID,
        rating,
        RATING_STAR_SIZE,
        &theme.palette,
        move |shell: &mut Shell, rating: Rating, _: &mut Tx| {
            shell.rate_album(owner, album_id.clone(), fallback_rating, rating);
        },
    );
    row()
        .items_center()
        .gap(ACTIONS_GAP)
        .child(play)
        .child(shuffle)
        .child(heart)
        .child(album_more_button(&album.album, ACTIONS_HEIGHT, theme))
        .child(row().pl(RATING_GAP).child(stars))
}
