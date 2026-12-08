use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, ElementId, Entity, EventEmitter, FontWeight,
    InteractiveElement, IntoElement, ParentElement, Render, ScrollHandle, SharedString,
    StatefulInteractiveElement, Styled, Task, Window, div, px,
};
use loom_domain::{PodcastChannel, PodcastEpisode};
use loom_subsonic::SubsonicError;

use self::rows::{render_channel, render_episode};
use super::header_button::render_header_button;
use super::page_section::{render_section, render_status};
use super::player_bar::PlayerBar;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;
use crate::theme::palette;

const PAGE_ID: &str = "podcasts-page";
const CHANNEL_ROW_PREFIX: &str = "podcast-channel";
const EPISODE_ROW_PREFIX: &str = "podcast-episode";
const NEWEST_ROW_PREFIX: &str = "podcast-newest";
pub(super) const BACK_ID: &str = "podcast-back";
const TITLE: &str = "Podcasts";
const BACK_LABEL: &str = "Back";
const NEWEST_HEADING: &str = "New episodes";
const SHOWS_HEADING: &str = "Shows";
const EPISODES_HEADING: &str = "Episodes";
const LOADING_LABEL: &str = "Loading podcasts…";
const FAILED_LABEL: &str = "Couldn't load the podcasts.";
const EMPTY_LABEL: &str = "No podcasts yet. Subscribe to them in your server's web interface.";
const NO_EPISODES_LABEL: &str = "This show has no episodes yet.";
pub(super) const NOT_DOWNLOADED: &str = "This episode isn't downloaded on the server yet.";
pub(super) const NEWEST_EPISODE_COUNT: u16 = 10;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const SECTION_GAP: f32 = 32.0;
const HEADER_GAP: f32 = 4.0;
const TITLE_SIZE: f32 = 32.0;
const SUBTITLE_SIZE: f32 = 14.0;

pub(super) fn channel_row_id(index: usize) -> ElementId {
    (CHANNEL_ROW_PREFIX, index).into()
}

pub(super) fn episode_row_id(index: usize) -> ElementId {
    (EPISODE_ROW_PREFIX, index).into()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EpisodeUnavailable(pub(super) &'static str);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EpisodeList {
    Newest,
    Channel,
}

impl EpisodeList {
    fn row_id(self, index: usize) -> ElementId {
        match self {
            Self::Newest => (NEWEST_ROW_PREFIX, index).into(),
            Self::Channel => episode_row_id(index),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Load<T> {
    Loading,
    Ready(T),
    Failed,
}

struct OpenChannel {
    channel: PodcastChannel,
    episodes: Load<Vec<PodcastEpisode>>,
}

pub(super) struct PodcastView {
    scroll: ScrollHandle,
    library: Arc<dyn MusicLibrary>,
    player: Option<Entity<PlayerBar>>,
    channels: Load<Vec<PodcastChannel>>,
    newest: Vec<PodcastEpisode>,
    open: Option<OpenChannel>,
    available: bool,
    loading: Option<Task<()>>,
    episodes_loading: Option<Task<()>>,
    checking: Option<Task<()>>,
}

impl EventEmitter<EpisodeUnavailable> for PodcastView {}

impl PodcastView {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        player: Option<Entity<PlayerBar>>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            scroll: ScrollHandle::new(),
            library,
            player,
            channels: Load::Loading,
            newest: Vec::new(),
            open: None,
            available: false,
            loading: None,
            episodes_loading: None,
            checking: None,
        };
        view.reload(cx);
        view
    }

    pub(super) const fn available(&self) -> bool {
        self.available
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        self.loading = Some(cx.spawn(async move |view, cx| {
            let (channels, newest) = cx
                .background_spawn(async move {
                    let channels = library.podcast_channels();
                    let newest = channels
                        .is_ok()
                        .then(|| library.newest_podcast_episodes(NEWEST_EPISODE_COUNT));
                    (channels, newest)
                })
                .await;
            if view
                .update(cx, |view, cx| view.finish_loading(channels, newest, cx))
                .is_err()
            {
                tracing::debug!("the podcast view closed before its channels loaded");
            }
        }));
        if let Some(open) = &self.open {
            let channel = open.channel.clone();
            self.load_episodes(channel, cx);
        }
    }

    fn finish_loading(
        &mut self,
        channels: Result<Vec<PodcastChannel>, SubsonicError>,
        newest: Option<Result<Vec<PodcastEpisode>, SubsonicError>>,
        cx: &mut Context<Self>,
    ) {
        match channels {
            Ok(channels) => {
                self.available = true;
                self.channels = Load::Ready(channels);
            }
            Err(error) => {
                tracing::debug!(%error, "the server does not list podcasts");
                if !matches!(self.channels, Load::Ready(_)) {
                    self.channels = Load::Failed;
                }
            }
        }
        match newest {
            Some(Ok(newest)) => self.newest = newest,
            Some(Err(error)) => tracing::warn!(%error, "could not load the newest episodes"),
            None => {}
        }
        cx.notify();
    }

    fn open_channel(&mut self, index: usize, cx: &mut Context<Self>) {
        let Load::Ready(channels) = &self.channels else {
            return;
        };
        let Some(channel) = channels.get(index).cloned() else {
            return;
        };
        self.load_episodes(channel, cx);
        cx.notify();
    }

    fn load_episodes(&mut self, channel: PodcastChannel, cx: &mut Context<Self>) {
        let library = Arc::clone(&self.library);
        let id = channel.id.clone();
        if self.open.as_ref().is_none_or(|open| open.channel.id != id) {
            self.open = Some(OpenChannel {
                channel,
                episodes: Load::Loading,
            });
        }
        self.episodes_loading = Some(cx.spawn(async move |view, cx| {
            let lookup = id.clone();
            let result = cx
                .background_spawn(async move { library.podcast_episodes(&lookup) })
                .await;
            let shown = view.update(cx, |view, cx| {
                let Some(open) = view.open.as_mut().filter(|open| open.channel.id == id) else {
                    return;
                };
                open.episodes = match result {
                    Ok(episodes) => Load::Ready(episodes),
                    Err(error) => {
                        tracing::warn!(%error, "could not load the podcast episodes");
                        Load::Failed
                    }
                };
                cx.notify();
            });
            if shown.is_err() {
                tracing::debug!("the podcast view closed before the episodes loaded");
            }
        }));
    }

    fn back(&mut self, cx: &mut Context<Self>) {
        self.open = None;
        self.episodes_loading = None;
        cx.notify();
    }

    fn episode(&self, list: EpisodeList, index: usize) -> Option<&PodcastEpisode> {
        match list {
            EpisodeList::Newest => self.newest.get(index),
            EpisodeList::Channel => match &self.open.as_ref()?.episodes {
                Load::Ready(episodes) => episodes.get(index),
                Load::Loading | Load::Failed => None,
            },
        }
    }

    fn episode_mut(&mut self, list: EpisodeList, index: usize) -> Option<&mut PodcastEpisode> {
        match list {
            EpisodeList::Newest => self.newest.get_mut(index),
            EpisodeList::Channel => match &mut self.open.as_mut()?.episodes {
                Load::Ready(episodes) => episodes.get_mut(index),
                Load::Loading | Load::Failed => None,
            },
        }
    }

    fn play_episode(&mut self, list: EpisodeList, index: usize, cx: &mut Context<Self>) {
        let Some(episode) = self.episode(list, index).cloned() else {
            return;
        };
        if let Some(track) = episode.track {
            self.play(track, cx);
            return;
        }
        let library = Arc::clone(&self.library);
        self.checking = Some(cx.spawn(async move |view, cx| {
            let id = episode.id.clone();
            let result = cx
                .background_spawn(async move { library.podcast_episode(&id) })
                .await;
            let handled = view.update(cx, |view, cx| {
                view.finish_check(list, index, &episode, result, cx);
            });
            if handled.is_err() {
                tracing::debug!("the podcast view closed before the episode was checked");
            }
        }));
    }

    fn finish_check(
        &mut self,
        list: EpisodeList,
        index: usize,
        checked: &PodcastEpisode,
        result: Result<PodcastEpisode, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let refreshed = match result {
            Ok(refreshed) => refreshed,
            Err(error) => {
                tracing::debug!(%error, "could not check the episode again");
                cx.emit(EpisodeUnavailable(NOT_DOWNLOADED));
                return;
            }
        };
        let Some(track) = refreshed.track.clone() else {
            cx.emit(EpisodeUnavailable(NOT_DOWNLOADED));
            return;
        };
        if let Some(shown) = self
            .episode_mut(list, index)
            .filter(|shown| shown.id == checked.id)
        {
            *shown = refreshed;
        }
        self.play(track, cx);
        cx.notify();
    }

    fn play(&self, track: loom_domain::Track, cx: &mut Context<Self>) {
        let Some(player) = &self.player else {
            tracing::warn!("playback is unavailable");
            return;
        };
        player.update(cx, |player, _| player.play(vec![track], 0));
    }

    #[cfg(test)]
    pub(super) fn shown_episodes(&self) -> Option<Vec<(String, bool)>> {
        let Load::Ready(episodes) = &self.open.as_ref()?.episodes else {
            return None;
        };
        Some(
            episodes
                .iter()
                .map(|episode| (episode.title.clone(), episode.is_downloaded()))
                .collect(),
        )
    }

    fn render_root(&self, cx: &Context<Self>) -> AnyElement {
        let channels = match &self.channels {
            Load::Loading => return render_status(LOADING_LABEL, cx),
            Load::Failed => return render_status(FAILED_LABEL, cx),
            Load::Ready(channels) if channels.is_empty() => return render_status(EMPTY_LABEL, cx),
            Load::Ready(channels) => channels,
        };
        let mut sections = Vec::new();
        if !self.newest.is_empty() {
            sections.push(render_section(
                NEWEST_HEADING,
                Self::render_episodes(EpisodeList::Newest, &self.newest, cx),
            ));
        }
        let rows = channels
            .iter()
            .enumerate()
            .map(|(index, channel)| render_channel(index, channel, cx));
        sections.push(render_section(
            SHOWS_HEADING,
            div().flex().flex_col().children(rows),
        ));
        div()
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .children(sections)
            .into_any_element()
    }

    fn render_channel_page(open: &OpenChannel, cx: &Context<Self>) -> AnyElement {
        match &open.episodes {
            Load::Loading => render_status(LOADING_LABEL, cx),
            Load::Failed => render_status(FAILED_LABEL, cx),
            Load::Ready(episodes) if episodes.is_empty() => render_status(NO_EPISODES_LABEL, cx),
            Load::Ready(episodes) => render_section(
                EPISODES_HEADING,
                Self::render_episodes(EpisodeList::Channel, episodes, cx),
            ),
        }
    }

    fn render_episodes(
        list: EpisodeList,
        episodes: &[PodcastEpisode],
        cx: &Context<Self>,
    ) -> impl IntoElement {
        div().flex().flex_col().children(
            episodes
                .iter()
                .enumerate()
                .map(|(index, episode)| render_episode(list, index, episode, cx)),
        )
    }

    fn render_header(&self, cx: &Context<Self>) -> impl IntoElement {
        let (title, subtitle): (SharedString, SharedString) = match &self.open {
            Some(open) => (
                open.channel.title.clone().into(),
                open.channel.description.clone().unwrap_or_default().into(),
            ),
            None => (SharedString::new_static(TITLE), SharedString::default()),
        };
        let entity = cx.entity();
        let back = self.open.is_some().then(|| {
            render_header_button(
                BACK_ID,
                IconName::ChevronLeft,
                BACK_LABEL,
                move |_, _, cx| entity.update(cx, PodcastView::back),
                cx,
            )
        });
        div()
            .flex()
            .items_end()
            .justify_between()
            .gap(px(SECTION_GAP))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(HEADER_GAP))
                    .child(
                        div()
                            .text_size(px(TITLE_SIZE))
                            .font_weight(FontWeight::BOLD)
                            .truncate()
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(SUBTITLE_SIZE))
                            .text_color(palette(cx).muted_text)
                            .truncate()
                            .child(subtitle),
                    ),
            )
            .children(back)
    }
}

impl Render for PodcastView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match &self.open {
            Some(open) => Self::render_channel_page(open, cx),
            None => self.render_root(cx),
        };
        div()
            .id(PAGE_ID)
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(self.render_header(cx))
            .child(body)
    }
}

mod rows;
#[cfg(test)]
mod tests;
