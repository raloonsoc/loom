use std::time::Duration;

use jiff::{Timestamp, ZonedDateTime};
use loom_domain::{PodcastChannel, PodcastEpisode};
use rune::{Cursor, El, Spring, Tx, col, icon, row as flex_row, text};

use super::{EpisodeList, channel_row_id};
use crate::shell::Shell;
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::{IconName, Palette};

pub(super) const UNAVAILABLE_LABEL: &str = "Not downloaded";
const DETAIL_SEPARATOR: &str = " · ";
const DATE_FORMAT: &str = "%b %-d, %Y";
const SECONDS_PER_MINUTE: u64 = 60;
const ROW_HEIGHT: f32 = 60.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 14.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 13.0;
const NAME_WEIGHT: f32 = 600.0;
const TEXT_WEIGHT: f32 = 400.0;
const ICON_BOX: f32 = 40.0;
const ICON_RADIUS: f32 = 12.0;
const ICON_SIZE: f32 = 18.0;
const BADGE_HEIGHT: f32 = 20.0;
const BADGE_PADDING_X: f32 = 6.0;
const BADGE_RADIUS: f32 = 7.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const UNAVAILABLE_OPACITY: f32 = 0.6;

pub(super) fn icon_box(glyph: IconName, palette: &Palette) -> El {
    col()
        .size(ICON_BOX, ICON_BOX)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(ICON_RADIUS)
        .fill(palette.icon_surface.into())
        .child(icon(glyph.icon(), ICON_SIZE).color(palette.text.into()))
}

fn row(key: String, palette: &Palette) -> El {
    hoverable(flex_row(), palette)
        .key(key)
        .w_full()
        .h(ROW_HEIGHT)
        .shrink_by(0.0)
        .px(ROW_PADDING_X)
        .items_center()
        .gap(ROW_GAP)
        .radius(ROW_RADIUS)
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
}

fn labels(name: String, detail: String, palette: &Palette, scale: f32) -> El {
    col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(name)
                .truncate()
                .font(gpui_text_style(NAME_SIZE, NAME_WEIGHT, scale))
                .color(palette.text.into()),
        )
        .child(
            text(detail)
                .truncate()
                .font(gpui_text_style(DETAIL_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

pub(super) fn render_channel(
    index: usize,
    channel: &PodcastChannel,
    palette: &Palette,
    scale: f32,
) -> El {
    row(channel_row_id(index), palette)
        .on_press(move |shell: &mut Shell, _: &mut Tx| shell.open_podcast_channel(index))
        .child(icon_box(IconName::Podcast, palette))
        .child(labels(
            channel.title.clone(),
            channel.description.clone().unwrap_or_default(),
            palette,
            scale,
        ))
        .child(
            icon(IconName::ChevronRight.icon(), ICON_SIZE)
                .shrink_by(0.0)
                .color(palette.muted_text.into()),
        )
}

pub(super) fn render_episode(
    list: EpisodeList,
    index: usize,
    episode: &PodcastEpisode,
    palette: &Palette,
    scale: f32,
) -> El {
    let downloaded = episode.is_downloaded();
    let label_palette = if downloaded {
        *palette
    } else {
        palette.unavailable(UNAVAILABLE_OPACITY).0
    };
    let mut line = row(list.row_id(index), palette)
        .on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.play_podcast_episode(list, index);
        })
        .child(icon_box(IconName::Play, palette))
        .child(labels(
            episode.title.clone(),
            episode_detail(episode),
            &label_palette,
            scale,
        ));
    if !downloaded {
        line = line.child(badge(palette, scale));
        if !palette.contrast.is_increased() {
            line = line.opacity(UNAVAILABLE_OPACITY);
        }
    }
    line
}

fn badge(palette: &Palette, scale: f32) -> El {
    flex_row()
        .h(BADGE_HEIGHT)
        .shrink_by(0.0)
        .px(BADGE_PADDING_X)
        .items_center()
        .radius(BADGE_RADIUS)
        .fill(palette.icon_surface.into())
        .child(
            text(UNAVAILABLE_LABEL)
                .font(gpui_text_style(BADGE_TEXT_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
}

fn episode_detail(episode: &PodcastEpisode) -> String {
    episode
        .published
        .map(published_date)
        .into_iter()
        .chain(episode.duration.map(format_duration))
        .collect::<Vec<_>>()
        .join(DETAIL_SEPARATOR)
}

fn published_date(published: Timestamp) -> String {
    published
        .to_zoned_datetime(ZonedDateTime::now().time_zone().clone())
        .date()
        .strftime(DATE_FORMAT)
        .to_string()
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}
