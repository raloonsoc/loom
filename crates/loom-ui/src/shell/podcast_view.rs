use std::sync::Arc;

use loom_domain::{PodcastChannel, PodcastChannelId, PodcastEpisode};
use loom_subsonic::SubsonicError;

use super::Shell;
use super::library::PageId;
use crate::background::{Change, Task};

pub(super) const BACK_ID: &str = "podcast-back";
pub(super) const NOT_DOWNLOADED: &str = "This episode isn't downloaded on the server yet.";
pub(super) const NEWEST_EPISODE_COUNT: u16 = 10;
type LoadedPodcasts = (
    Result<Vec<PodcastChannel>, SubsonicError>,
    Option<Result<Vec<PodcastEpisode>, SubsonicError>>,
);
const CHANNEL_ROW_PREFIX: &str = "podcast-channel";
const EPISODE_ROW_PREFIX: &str = "podcast-episode";
const NEWEST_ROW_PREFIX: &str = "podcast-newest";
const PODCASTS_TASK: &str = "loom-podcasts-probe";
const PODCAST_EPISODES_TASK: &str = "loom-podcast-episodes";
const PODCAST_EPISODE_TASK: &str = "loom-podcast-episode";
pub(super) const SECTION_GAP: f32 = 32.0;

pub(super) fn channel_row_id(index: usize) -> String {
    format!("{CHANNEL_ROW_PREFIX}-{index}")
}

pub(super) fn episode_row_id(index: usize) -> String {
    format!("{EPISODE_ROW_PREFIX}-{index}")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EpisodeList {
    Newest,
    Channel,
}

impl EpisodeList {
    fn row_id(self, index: usize) -> String {
        match self {
            Self::Newest => format!("{NEWEST_ROW_PREFIX}-{index}"),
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

pub(crate) struct PodcastView {
    channels: Load<Vec<PodcastChannel>>,
    newest: Vec<PodcastEpisode>,
    open: Option<OpenChannel>,
    available: bool,
    loading: Option<Task>,
    episodes_loading: Option<Task>,
    checking: Option<Task>,
}

impl PodcastView {
    pub(super) const fn new() -> Self {
        Self {
            channels: Load::Loading,
            newest: Vec::new(),
            open: None,
            available: false,
            loading: None,
            episodes_loading: None,
            checking: None,
        }
    }

    #[must_use]
    pub const fn available(&self) -> bool {
        self.available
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

    fn fail(&mut self) {
        if !matches!(self.channels, Load::Ready(_)) {
            self.channels = Load::Failed;
        }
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
}

impl Default for PodcastView {
    fn default() -> Self {
        Self::new()
    }
}

impl Shell {
    pub(super) fn reload_podcasts(&mut self) {
        let Some((owner, library)) = self
            .browser()
            .map(|browser| (browser.id, Arc::clone(&browser.library)))
        else {
            return;
        };
        let background = self.background.clone();
        let scheduled = background.run(
            PODCASTS_TASK,
            move || {
                let channels = library.podcast_channels();
                let newest = channels
                    .is_ok()
                    .then(|| library.newest_podcast_episodes(NEWEST_EPISODE_COUNT));
                (channels, newest)
            },
            move |shell, result, _| shell.finish_podcasts(owner, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.podcasts.loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not check podcasts");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.podcasts.loading = None;
                    browser.extras.podcasts.fail();
                }
            }
        }
        let open = self
            .browser_owned(owner)
            .and_then(|browser| browser.extras.podcasts.open.as_ref())
            .map(|open| open.channel.clone());
        if let Some(channel) = open {
            self.load_podcast_episodes(owner, channel);
        }
    }

    fn finish_podcasts(&mut self, owner: PageId, result: LoadedPodcasts) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let view = &mut browser.extras.podcasts;
        view.loading = None;
        let (channels, newest) = result;
        match channels {
            Ok(channels) => {
                view.available = true;
                view.channels = Load::Ready(channels);
            }
            Err(error) => {
                tracing::debug!(%error, "the server does not list podcasts");
                view.fail();
            }
        }
        match newest {
            Some(Ok(newest)) => view.newest = newest,
            Some(Err(error)) => tracing::warn!(%error, "could not load the newest episodes"),
            None => {}
        }
        Change::Visible
    }

    pub(super) fn open_podcast_channel(&mut self, index: usize) {
        let Some((owner, channel)) = self.browser().and_then(|browser| {
            let Load::Ready(channels) = &browser.extras.podcasts.channels else {
                return None;
            };
            channels
                .get(index)
                .cloned()
                .map(|channel| (browser.id, channel))
        }) else {
            return;
        };
        self.load_podcast_episodes(owner, channel);
    }

    fn load_podcast_episodes(&mut self, owner: PageId, channel: PodcastChannel) {
        let id = channel.id.clone();
        let Some(library) = self
            .browser_owned(owner)
            .map(|browser| Arc::clone(&browser.library))
        else {
            return;
        };
        if let Some(browser) = self.browser_owned_mut(owner) {
            let view = &mut browser.extras.podcasts;
            if view.open.as_ref().is_none_or(|open| open.channel.id != id) {
                view.open = Some(OpenChannel {
                    channel,
                    episodes: Load::Loading,
                });
            }
        }
        let background = self.background.clone();
        let lookup = id.clone();
        let requested = id.clone();
        let scheduled = background.run(
            PODCAST_EPISODES_TASK,
            move || library.podcast_episodes(&lookup),
            move |shell, result, _| shell.finish_podcast_episodes(owner, &requested, result),
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.podcasts.episodes_loading = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the podcast episodes");
                if let Some(browser) = self.browser_owned_mut(owner) {
                    let view = &mut browser.extras.podcasts;
                    view.episodes_loading = None;
                    let Some(open) = view.open.as_mut().filter(|open| open.channel.id == id) else {
                        return;
                    };
                    if matches!(open.episodes, Load::Loading) {
                        open.episodes = Load::Failed;
                    }
                }
            }
        }
    }

    fn finish_podcast_episodes(
        &mut self,
        owner: PageId,
        id: &PodcastChannelId,
        result: Result<Vec<PodcastEpisode>, SubsonicError>,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let view = &mut browser.extras.podcasts;
        {
            let Some(open) = view.open.as_mut().filter(|open| open.channel.id == *id) else {
                return Change::Silent;
            };
            open.episodes = match result {
                Ok(episodes) => Load::Ready(episodes),
                Err(error) => {
                    tracing::warn!(%error, "could not load the podcast episodes");
                    Load::Failed
                }
            };
        }
        view.episodes_loading = None;
        Change::Visible
    }

    fn back_from_podcast_channel(&mut self) {
        if let Some(browser) = self.browser_mut() {
            let view = &mut browser.extras.podcasts;
            view.open = None;
            view.episodes_loading = None;
        }
    }

    fn play_podcast_episode(&mut self, list: EpisodeList, index: usize) {
        let Some((owner, library, episode)) = self.browser().and_then(|browser| {
            let episode = browser.extras.podcasts.episode(list, index)?.clone();
            Some((browser.id, Arc::clone(&browser.library), episode))
        }) else {
            return;
        };
        if let Some(track) = episode.track.clone() {
            self.play_tracks(vec![track], 0);
            return;
        }
        let lookup = episode.id.clone();
        let background = self.background.clone();
        let scheduled = background.run(
            PODCAST_EPISODE_TASK,
            move || library.podcast_episode(&lookup),
            move |shell, result, _| {
                shell.finish_podcast_check(owner, list, index, &episode, result)
            },
        );
        match scheduled {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.extras.podcasts.checking = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not check the episode again");
                self.show_notice(NOT_DOWNLOADED);
            }
        }
    }

    fn finish_podcast_check(
        &mut self,
        owner: PageId,
        list: EpisodeList,
        index: usize,
        checked: &PodcastEpisode,
        result: Result<PodcastEpisode, SubsonicError>,
    ) -> Change {
        let checked_track = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return Change::Silent;
            };
            let view = &mut browser.extras.podcasts;
            view.checking = None;
            match result {
                Ok(refreshed) => {
                    let track = refreshed.track.clone();
                    if track.is_some()
                        && let Some(shown) = view
                            .episode_mut(list, index)
                            .filter(|shown| shown.id == checked.id)
                    {
                        *shown = refreshed;
                    }
                    track
                }
                Err(error) => {
                    tracing::debug!(%error, "could not check the episode again");
                    None
                }
            }
        };
        if let Some(track) = checked_track {
            self.play_tracks(vec![track], 0);
        } else {
            self.show_notice(NOT_DOWNLOADED);
        }
        Change::Visible
    }
}

mod render;
pub(super) use render::render;
mod rows;
#[cfg(test)]
mod tests;
