use loom_domain::PodcastEpisode;
use rune::{El, ScrollSpec, Tx, col, row, text};

use super::super::album_tile::PAGE_PADDING;
use super::super::chrome::PAGE_BOTTOM;
use super::super::page_heading::{HEADING_TOP, lone_heading};
use super::super::{PageScroll, Shell};
use super::rows;
use super::{BACK_ID, EpisodeList, Load, OpenChannel, PodcastView, SECTION_GAP};
use crate::theme::gpui_text_style;
use crate::visual::{fade_edges, small_pill};
use crate::{ActiveTheme, IconName, Palette, page_section, status_text};

const PODCASTS_PAGE_ID: &str = "podcasts-page";
const TITLE: &str = "Podcasts";
const BACK_LABEL: &str = "Back";
const NEWEST_HEADING: &str = "New episodes";
const SHOWS_HEADING: &str = "Shows";
const EPISODES_HEADING: &str = "Episodes";
const LOADING_LABEL: &str = "Loading podcasts…";
const FAILED_LABEL: &str = "Couldn't load the podcasts.";
const EMPTY_LABEL: &str = "No podcasts yet. Subscribe to them in your server's web interface.";
const NO_EPISODES_LABEL: &str = "This show has no episodes yet.";
const HEADER_GAP: f32 = 2.0;
const SUBTITLE_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;

pub(in crate::shell) fn render(
    shell: &Shell,
    scroll: &PageScroll,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let Some(view) = shell.browser().map(|browser| &browser.extras.podcasts) else {
        return rune::el();
    };
    let palette = &theme.palette;
    let body = match &view.open {
        Some(open) => render_channel_page(open, palette, scale),
        None => render_root(view, palette, scale),
    };
    let content = col()
        .key(PODCASTS_PAGE_ID)
        .w_full()
        .px(PAGE_PADDING)
        .pt(HEADING_TOP)
        .pb(PAGE_BOTTOM)
        .gap(SECTION_GAP)
        .child(render_header(view, theme, scale))
        .child(body);
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .child(content),
    );
    scroll.attach(viewport)
}

fn render_header(view: &PodcastView, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let (title, subtitle) = match &view.open {
        Some(open) => (
            open.channel.title.as_str(),
            open.channel.description.clone(),
        ),
        None => (TITLE, None),
    };
    let mut header = row()
        .w_full()
        .items_end()
        .justify_between()
        .gap(SECTION_GAP)
        .child(
            col()
                .grow(1.0)
                .min_w(0.0)
                .gap(HEADER_GAP)
                .child(lone_heading(title, palette, scale))
                .children(subtitle.map(|subtitle| {
                    text(subtitle)
                        .truncate()
                        .font(gpui_text_style(SUBTITLE_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into())
                })),
        );
    if view.open.is_some() {
        header = header.child(
            small_pill(BACK_ID, IconName::ChevronLeft, BACK_LABEL, theme, scale)
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.back_from_podcast_channel()),
        );
    }
    header
}

fn render_root(view: &PodcastView, palette: &Palette, scale: f32) -> El {
    let channels = match &view.channels {
        Load::Loading => return status_text(LOADING_LABEL, palette, scale),
        Load::Failed => return status_text(FAILED_LABEL, palette, scale),
        Load::Ready(channels) if channels.is_empty() => {
            return status_text(EMPTY_LABEL, palette, scale);
        }
        Load::Ready(channels) => channels,
    };
    let mut sections = Vec::new();
    if !view.newest.is_empty() {
        sections.push(page_section(
            NEWEST_HEADING,
            render_episodes(EpisodeList::Newest, &view.newest, palette, scale),
            palette,
            scale,
        ));
    }
    let rows = col().w_full().children(
        channels
            .iter()
            .enumerate()
            .map(|(index, channel)| rows::render_channel(index, channel, palette, scale)),
    );
    sections.push(page_section(SHOWS_HEADING, rows, palette, scale));
    col().w_full().gap(SECTION_GAP).children(sections)
}

fn render_channel_page(open: &OpenChannel, palette: &Palette, scale: f32) -> El {
    match &open.episodes {
        Load::Loading => status_text(LOADING_LABEL, palette, scale),
        Load::Failed => status_text(FAILED_LABEL, palette, scale),
        Load::Ready(episodes) if episodes.is_empty() => {
            status_text(NO_EPISODES_LABEL, palette, scale)
        }
        Load::Ready(episodes) => page_section(
            EPISODES_HEADING,
            render_episodes(EpisodeList::Channel, episodes, palette, scale),
            palette,
            scale,
        ),
    }
}

fn render_episodes(
    list: EpisodeList,
    episodes: &[PodcastEpisode],
    palette: &Palette,
    scale: f32,
) -> El {
    col().w_full().children(
        episodes
            .iter()
            .enumerate()
            .map(|(index, episode)| rows::render_episode(list, index, episode, palette, scale)),
    )
}
