use loom_domain::{Favorite, Rating, Track};
use loom_subsonic::StarTarget;
use rune::{BackdropBlur, Cursor, Cx, El, Spring, Tx, col, el, icon, row, text};

use super::menus::{MORE_SIZE, with_track_menu};
use super::release::disc_title;
use super::{AlbumPage, LoadedAlbum, TrackRow};
use crate::shell::Shell;
use crate::shell::annotation_sync::{favorite_label, heart_icon};
use crate::shell::library::{Browser, PageId};
use crate::shell::title_bar::TITLE_BAR_HEIGHT;
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::visual::outline_selected;
use crate::visual::{playing_mark, rating_stars, truncated_text};
use crate::{ActiveTheme, IconName, Palette};

const TRACK_ID_PREFIX: &str = "album-track";
const DURATION_ID_PREFIX: &str = "album-track-duration";
pub(super) const CLOCK_HEADER_ID: &str = "album-duration-header";
const HEART_ID_PREFIX: &str = "album-track-heart";
const RATING_ID_PREFIX: &str = "album-track-rating";
const MORE_ID_PREFIX: &str = "album-track-more";
const DISC_TITLE_ID_PREFIX: &str = "album-disc-title";
const NUMBER_HEADER: &str = "#";
const TITLE_HEADER: &str = "Title";

const HEADER_HEIGHT: f32 = 32.0;
const ROW_HEIGHT: f32 = 46.0;
const ROW_PADDING_X: f32 = 16.0;
const ROW_RADIUS: f32 = 12.0;
const NUMBER_WIDTH: f32 = 32.0;
const ROW_TEXT_SIZE: f32 = 14.0;
const ROW_TEXT_WEIGHT: f32 = 400.0;
const TITLE_TEXT_SIZE: f32 = 15.0;
const TITLE_WEIGHT: f32 = 500.0;
const PLAYING_TITLE_WEIGHT: f32 = 600.0;
const HEADER_TEXT_SIZE: f32 = 13.0;
const HEADER_TEXT_WEIGHT: f32 = 500.0;
const CLOCK_SIZE: f32 = 16.0;
const ROW_PLAY_ICON_SIZE: f32 = 11.0;
const FEATURING_GAP: f32 = 8.0;
const HEART_SIZE: f32 = 14.0;
const HEART_GAP: f32 = 20.0;
const RATING_STAR_SIZE: f32 = 12.0;
const DISC_TITLE_TOP: f32 = 20.0;
const DISC_TITLE_BOTTOM: f32 = 6.0;
const DISC_TITLE_GAP: f32 = 8.0;
const DISC_TITLE_SIZE: f32 = 13.0;
const DISC_TITLE_WEIGHT: f32 = 500.0;
const HAIRLINE: f32 = 1.0;
const STUCK_REVEAL_SPAN: f32 = 8.0;
const STUCK_BLUR_SIGMA: f32 = 24.0;
const DISC_ICON_SIZE: f32 = 14.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;
const TABULAR: [([u8; 4], u16); 1] = [(*b"tnum", 1)];

pub(super) fn disc_title_id(disc: u32) -> String {
    format!("{DISC_TITLE_ID_PREFIX}-{disc}")
}

pub(in crate::shell) fn track_id(position: usize) -> String {
    format!("{TRACK_ID_PREFIX}-{position}")
}

pub(super) fn duration_id(position: usize) -> String {
    format!("{DURATION_ID_PREFIX}-{position}")
}

pub(super) fn heart_id(position: usize) -> String {
    format!("{HEART_ID_PREFIX}-{position}")
}

pub(super) fn rating_group(position: usize) -> String {
    format!("{RATING_ID_PREFIX}-{position}")
}

pub(super) fn track_more_id(position: usize) -> String {
    format!("{MORE_ID_PREFIX}-{position}")
}

#[cfg(test)]
pub(super) fn track_star_id(position: usize, star: Rating) -> String {
    format!("{}/rating-{}", rating_group(position), u8::from(star))
}

struct RowContext<'a> {
    browser: &'a Browser,
    page: &'a AlbumPage,
    cx: &'a Cx<Shell>,
    theme: &'a ActiveTheme,
    scale: f32,
}

pub(super) fn render(
    browser: &Browser,
    page: &AlbumPage,
    album: &LoadedAlbum,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let context = RowContext {
        browser,
        page,
        cx,
        theme,
        scale,
    };
    let mut sections: Vec<El> = Vec::new();
    let mut section = col().w_full();
    let mut previous_disc = None;
    for (position, index) in page.visible_positions().into_iter().enumerate() {
        let (Some(row_data), Some(track)) = (album.rows.get(index), album.tracks.get(index)) else {
            continue;
        };
        if track.disc_number != previous_disc {
            previous_disc = track.disc_number;
            sections.push(std::mem::replace(&mut section, col().w_full()));
            if let (Some(disc), Some(title)) = (
                track.disc_number,
                disc_title(&album.album.metadata, track.disc_number),
            ) {
                section = section.child(render_disc_title(disc, title, theme, scale));
            }
        }
        section = section.child(render_row(&context, position, index, row_data, track));
    }
    sections.push(section);
    col()
        .w_full()
        .child(header_row(palette, scale))
        .children(sections)
}

fn header_row(palette: &Palette, scale: f32) -> El {
    let style = gpui_text_style(HEADER_TEXT_SIZE, HEADER_TEXT_WEIGHT, scale);
    row()
        .w_full()
        .h(HEADER_HEIGHT)
        .px(ROW_PADDING_X)
        .items_center()
        .child(
            row().w(NUMBER_WIDTH).shrink_by(0.0).child(
                text(NUMBER_HEADER)
                    .font(style)
                    .color(palette.muted_text.into()),
            ),
        )
        .child(
            row().grow(1.0).min_w(0.0).child(
                text(TITLE_HEADER)
                    .font(style)
                    .color(palette.muted_text.into()),
            ),
        )
        .child(
            row()
                .key(CLOCK_HEADER_ID)
                .shrink_by(0.0)
                .child(icon(IconName::Clock.icon(), CLOCK_SIZE).color(palette.muted_text.into())),
        )
        .child(row().w(MORE_SIZE).shrink_by(0.0))
}

fn render_disc_title(disc: u32, title: &str, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    row()
        .key(disc_title_id(disc))
        .w_full()
        .pt(DISC_TITLE_TOP)
        .pb(DISC_TITLE_BOTTOM)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(DISC_TITLE_GAP)
        .sticky_top(TITLE_BAR_HEIGHT)
        .hit()
        .child(stuck_backing(theme))
        .child(icon(IconName::Album.icon(), DISC_ICON_SIZE).color(palette.muted_text.into()))
        .child(
            text(title.to_owned())
                .min_w(0.0)
                .shrink_by(1.0)
                .wrap()
                .font(gpui_text_style(DISC_TITLE_SIZE, DISC_TITLE_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn stuck_backing(theme: &ActiveTheme) -> El {
    let palette = &theme.palette;
    let ground = theme.page_cover();
    let backing = el()
        .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
        .motion(Spring::NONE)
        .fill(ground.into())
        .border_sides([0.0, 0.0, HAIRLINE, 0.0], palette.border.into())
        .stuck_reveal(STUCK_REVEAL_SPAN);
    if ground.a < 1.0 {
        backing.backdrop_blur(BackdropBlur::new(STUCK_BLUR_SIGMA))
    } else {
        backing
    }
}

fn render_row(
    context: &RowContext<'_>,
    position: usize,
    index: usize,
    row_data: &TrackRow,
    track: &Track,
) -> El {
    let palette = &context.theme.palette;
    let owner = context.browser.id;
    let page_id = context.page.id;
    let playing = context.page.is_playing(index);
    let favorite = context
        .browser
        .annotations
        .favorite_for(&StarTarget::Track(track.id.clone()), track.favorite);
    let rating = context
        .browser
        .annotations
        .rating_for(&StarTarget::Track(track.id.clone()), track.rating);
    let mut line = row()
        .key(track_id(position))
        .w_full()
        .h(ROW_HEIGHT)
        .px(ROW_PADDING_X)
        .items_center()
        .radius(ROW_RADIUS)
        .motion(Spring::NONE)
        .hover_group_pointer()
        .cursor(Cursor::Pointer)
        .on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.play_album_from(owner, page_id, index);
        })
        .focusable(false);
    if playing {
        line = outline_selected(line.fill(palette.positive_surface.into()), palette);
    } else {
        line = hoverable(line, palette);
    }
    let line = line
        .child(number_cell(context, position, row_data, playing))
        .child(title_cell(row_data, playing, palette, context.scale))
        .child(rating_cell(owner, position, track, rating, palette))
        .child(heart_cell(owner, position, track, favorite, palette))
        .child(
            text(row_data.duration.clone())
                .key(duration_id(position))
                .font(gpui_text_style(
                    ROW_TEXT_SIZE,
                    ROW_TEXT_WEIGHT,
                    context.scale,
                ))
                .font_features(TABULAR)
                .color(palette.muted_text.into()),
        );
    with_track_menu(line, position, track, palette)
}

fn number_cell(
    context: &RowContext<'_>,
    position: usize,
    row_data: &TrackRow,
    playing: bool,
) -> El {
    let palette = &context.theme.palette;
    let cell = row().w(NUMBER_WIDTH).shrink_by(0.0).items_center();
    if let Some((_, state)) = context.page.now_playing.as_ref().filter(|_| playing) {
        return cell.child(playing_mark(
            format!("album-playing-mark-{position}"),
            *state,
            palette,
            context.cx,
        ));
    }
    let line_height = gpui_text_style(ROW_TEXT_SIZE, ROW_TEXT_WEIGHT, context.scale).line_px();
    cell.child(
        text(row_data.number.clone())
            .font(gpui_text_style(
                ROW_TEXT_SIZE,
                ROW_TEXT_WEIGHT,
                context.scale,
            ))
            .font_features(TABULAR)
            .color(palette.muted_text.into())
            .group_opacity(SHOWN, HIDDEN),
    )
    .child(
        el().absolute(0.0, (line_height - ROW_PLAY_ICON_SIZE) / 2.0)
            .motion(Spring::NONE)
            .group_opacity(HIDDEN, SHOWN)
            .child(icon(IconName::Play.icon(), ROW_PLAY_ICON_SIZE).color(palette.text.into())),
    )
}

fn title_cell(row_data: &TrackRow, playing: bool, palette: &Palette, scale: f32) -> El {
    let style = gpui_text_style(ROW_TEXT_SIZE, ROW_TEXT_WEIGHT, scale);
    let (title_color, title_weight) = if playing {
        (palette.playing_accent, PLAYING_TITLE_WEIGHT)
    } else {
        (palette.text, TITLE_WEIGHT)
    };
    let mut cell = row()
        .grow(1.0)
        .min_w(0.0)
        .items_center()
        .gap(FEATURING_GAP)
        .child(
            truncated_text(&row_data.title)
                .shrink_by(0.0)
                .max_w_full()
                .font(gpui_text_style(TITLE_TEXT_SIZE, title_weight, scale))
                .color(title_color.into()),
        );
    if let Some(featuring) = &row_data.featuring {
        cell = cell.child(
            truncated_text(featuring)
                .min_w(0.0)
                .font(style)
                .color(palette.muted_text.into()),
        );
    }
    cell
}

fn rating_cell(
    owner: PageId,
    position: usize,
    track: &Track,
    rating: Rating,
    palette: &Palette,
) -> El {
    let mut cell = row().shrink_by(0.0).mr(HEART_GAP);
    if rating == Rating::Unrated {
        cell = cell.group_opacity(HIDDEN, SHOWN);
    }
    let id = track.id.clone();
    let fallback = track.rating;
    cell.child(rating_stars::<Shell>(
        rating_group(position),
        rating,
        RATING_STAR_SIZE,
        palette,
        move |shell: &mut Shell, rating: Rating, _: &mut Tx| {
            shell.rate_track(owner, id.clone(), fallback, rating);
        },
    ))
}

fn heart_cell(
    owner: PageId,
    position: usize,
    track: &Track,
    favorite: Favorite,
    palette: &Palette,
) -> El {
    let starred = favorite == Favorite::Starred;
    let id = track.id.clone();
    let fallback = track.favorite;
    let mut cell = row()
        .key(heart_id(position))
        .shrink_by(0.0)
        .mr(HEART_GAP)
        .role("button")
        .label(favorite_label(favorite))
        .help(favorite_label(favorite))
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.toggle_track_favorite(owner, id.clone(), fallback);
        })
        .focusable(false);
    if !starred {
        cell = cell.group_opacity(HIDDEN, SHOWN);
    }
    cell.child(
        icon(heart_icon(favorite).icon(), HEART_SIZE).color(if starred {
            palette.playing_accent.into()
        } else {
            palette.muted_text.into()
        }),
    )
}
