use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, ElementId, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, TestSupportExt, div, px, svg,
};
use jiff::{Timestamp, ZonedDateTime};
use loom_domain::{PodcastChannel, PodcastEpisode};

use super::super::album_detail::format_duration;
use super::{EpisodeList, PodcastView, channel_row_id};
use crate::assets::IconName;
use crate::theme::palette;

const UNAVAILABLE_LABEL: &str = "Not downloaded";
const DETAIL_SEPARATOR: &str = " · ";
const DATE_FORMAT: &str = "%b %-d, %Y";
const ROW_HEIGHT: f32 = 52.0;
const ROW_PADDING_X: f32 = 12.0;
const ROW_GAP: f32 = 12.0;
const ROW_RADIUS: f32 = 8.0;
const NAME_SIZE: f32 = 14.0;
const DETAIL_SIZE: f32 = 12.0;
const ICON_BOX: f32 = 32.0;
const ICON_RADIUS: f32 = 8.0;
const ICON_SIZE: f32 = 16.0;
const BADGE_HEIGHT: f32 = 20.0;
const BADGE_PADDING_X: f32 = 6.0;
const BADGE_RADIUS: f32 = 4.0;
const BADGE_TEXT_SIZE: f32 = 11.0;
const UNAVAILABLE_OPACITY: f32 = 0.6;

pub(super) fn icon_box(icon: IconName, cx: &Context<PodcastView>) -> impl IntoElement {
    let theme = palette(cx);
    div()
        .size(px(ICON_BOX))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(ICON_RADIUS))
        .bg(theme.icon_surface)
        .child(
            svg()
                .path(icon.path())
                .size(px(ICON_SIZE))
                .text_color(theme.text),
        )
}

fn row(id: ElementId, cx: &Context<PodcastView>) -> gpui_kit::Stateful<gpui_kit::Div> {
    let theme = palette(cx);
    div()
        .id(id)
        .h(px(ROW_HEIGHT))
        .px(px(ROW_PADDING_X))
        .flex()
        .items_center()
        .gap(px(ROW_GAP))
        .rounded(px(ROW_RADIUS))
        .cursor_pointer()
        .hover(move |style| style.bg(theme.hover_background))
}

fn labels(name: SharedString, detail: SharedString, cx: &Context<PodcastView>) -> impl IntoElement {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(div().truncate().text_size(px(NAME_SIZE)).child(name))
        .child(
            div()
                .truncate()
                .text_size(px(DETAIL_SIZE))
                .text_color(palette(cx).muted_text)
                .child(detail),
        )
}

pub(super) fn render_channel(
    index: usize,
    channel: &PodcastChannel,
    cx: &Context<PodcastView>,
) -> AnyElement {
    row(channel_row_id(index), cx)
        .test_support()
        .on_click(cx.listener(move |view, _, _, cx| view.open_channel(index, cx)))
        .child(icon_box(IconName::Podcast, cx))
        .child(labels(
            channel.title.clone().into(),
            channel.description.clone().unwrap_or_default().into(),
            cx,
        ))
        .child(
            svg()
                .path(IconName::ChevronRight.path())
                .size(px(ICON_SIZE))
                .text_color(palette(cx).muted_text),
        )
        .into_any_element()
}

pub(super) fn render_episode(
    list: EpisodeList,
    index: usize,
    episode: &PodcastEpisode,
    cx: &Context<PodcastView>,
) -> AnyElement {
    let theme = palette(cx);
    let downloaded = episode.is_downloaded();
    row(list.row_id(index), cx)
        .test_support()
        .on_click(cx.listener(move |view, _, _, cx| view.play_episode(list, index, cx)))
        .when(!downloaded, |row| row.opacity(UNAVAILABLE_OPACITY))
        .child(icon_box(IconName::Play, cx))
        .child(labels(
            episode.title.clone().into(),
            episode_detail(episode).into(),
            cx,
        ))
        .when(!downloaded, |row| {
            row.child(
                div()
                    .h(px(BADGE_HEIGHT))
                    .px(px(BADGE_PADDING_X))
                    .flex()
                    .items_center()
                    .rounded(px(BADGE_RADIUS))
                    .bg(theme.icon_surface)
                    .text_size(px(BADGE_TEXT_SIZE))
                    .text_color(theme.muted_text)
                    .child(UNAVAILABLE_LABEL),
            )
        })
        .into_any_element()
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
