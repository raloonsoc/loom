use loom_domain::{ArtistDetail, Favorite};
use loom_subsonic::StarTarget;
use rune::{El, Tx, col, row, text};

use super::releases;
use super::{ArtistPage, covers};
use crate::shell::Shell;
use crate::shell::annotation_sync::{favorite_label, heart_color, heart_icon};
use crate::shell::instant_mix::MixSeed;
use crate::shell::library::Browser;
use crate::shell::page_header::{
    self, ACTIONS_GAP, ACTIONS_HEIGHT, Backing, FRAMED_GAP, FRAMED_SIZE, SUMMARY_BOTTOM,
    SUMMARY_SIZE, SUMMARY_TOP, SUMMARY_WEIGHT, frame,
};
use crate::theme::gpui_text_style;
use crate::visual::{PillKind, pill_button, round_button};
use crate::{ActiveTheme, IconName, TileShape, render_cover};

pub(super) const TITLE_ID: &str = "artist-title";
pub(super) const PLAY_ID: &str = "artist-play";
pub(super) const START_MIX_ID: &str = "artist-start-mix";
pub(super) const ARTIST_HEART_ID: &str = "artist-heart";
pub(super) const FRAMED_KEY: &str = "artist-framed-photo";
const PLAY_LABEL: &str = "Play";
const START_MIX_LABEL: &str = "Start mix";

pub(super) fn render(
    browser: &Browser,
    page: &ArtistPage,
    detail: &ArtistDetail,
    backing: Backing,
    room: f32,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let picture = page.picture(&browser.covers);
    let photo = picture.filter(|_| backing == Backing::Page).map(|id| {
        render_cover(
            browser.covers.sharpest(id),
            IconName::Artist,
            FRAMED_SIZE,
            TileShape::Round,
            palette,
        )
        .key(FRAMED_KEY)
    });
    let room = if photo.is_some() {
        room - FRAMED_SIZE - FRAMED_GAP
    } else {
        room
    };
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .items_start()
        .child(page_header::title(
            TITLE_ID,
            &detail.artist.name,
            room,
            palette,
            scale,
        ))
        .child(
            text(releases::counted(&detail.albums))
                .wrap()
                .mt(SUMMARY_TOP)
                .mb(SUMMARY_BOTTOM)
                .font(gpui_text_style(SUMMARY_SIZE, SUMMARY_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
        .child(actions(browser, detail, theme, scale));
    let content = row()
        .w_full()
        .items_end()
        .gap(FRAMED_GAP)
        .children(photo)
        .child(words);
    covers::show_large(
        frame(backing, content),
        page.id,
        picture
            .into_iter()
            .chain(&detail.artist.cover_art)
            .cloned()
            .collect(),
        picture.cloned(),
        page.detail_revision,
    )
}

fn actions(browser: &Browser, detail: &ArtistDetail, theme: &ActiveTheme, scale: f32) -> El {
    let artist = &detail.artist;
    let (played, name) = (artist.id.clone(), artist.name.clone());
    let play = pill_button(
        PLAY_ID,
        IconName::Play,
        PLAY_LABEL,
        PillKind::Primary,
        theme,
        scale,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| {
        shell.play_artist(played.clone(), name.clone());
    });
    let mixed = artist.id.clone();
    let mix = pill_button(
        START_MIX_ID,
        IconName::Shuffle,
        START_MIX_LABEL,
        PillKind::Quiet,
        theme,
        scale,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| {
        shell.start_mix(MixSeed::Artist(mixed.clone()));
    });
    let target = StarTarget::Artist(artist.id.clone());
    let favorite: Favorite = browser.annotations.favorite_for(&target, artist.favorite);
    let liked = artist.id.clone();
    let heart = round_button(
        ARTIST_HEART_ID,
        ACTIONS_HEIGHT,
        heart_icon(favorite),
        heart_color(favorite, theme),
        favorite_label(favorite),
        theme,
    )
    .on_press(move |shell: &mut Shell, _: &mut Tx| {
        shell.toggle_artist_favorite(liked.clone());
    });
    row()
        .items_center()
        .gap(ACTIONS_GAP)
        .child(play)
        .child(mix)
        .child(heart)
}
