use loom_domain::PodcastEpisode;
use rune::{Cx, El, ScrollSpec, col, row, text};

use super::super::{PageScroll, Shell};
use super::rows;
use super::{BACK_ID, EpisodeList, Load, OpenChannel, PodcastView, SECTION_GAP};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;
use crate::{ActiveTheme, IconName, Palette, header_button, page_section, status_text};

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
const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 32.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUBTITLE_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;

pub(in crate::shell) fn render(
    shell: &Shell,
    scroll: &PageScroll,
    cx: &Cx<Shell>,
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
        .padding(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .gap(SECTION_GAP)
        .child(render_header(view, cx, palette, scale))
        .child(body);
    let viewport = fade_edges(
        palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .fill(palette.page_surface.into())
            .child(content),
    );
    scroll.attach(viewport)
}

fn render_header(view: &PodcastView, cx: &Cx<Shell>, palette: &Palette, scale: f32) -> El {
    let (title, subtitle) = match &view.open {
        Some(open) => (
            open.channel.title.clone(),
            open.channel.description.clone().unwrap_or_default(),
        ),
        None => (TITLE.to_owned(), String::new()),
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
                .child(
                    text(title)
                        .truncate()
                        .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale))
                        .color(palette.text.into()),
                )
                .child(
                    text(subtitle)
                        .truncate()
                        .font(gpui_text_style(SUBTITLE_SIZE, TEXT_WEIGHT, scale))
                        .color(palette.muted_text.into()),
                ),
        );
    if view.open.is_some() {
        header = header.child(header_button(
            BACK_ID,
            IconName::ChevronLeft,
            BACK_LABEL,
            palette,
            cx,
            |shell, _| shell.back_from_podcast_channel(),
        ));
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
