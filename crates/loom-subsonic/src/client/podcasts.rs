use loom_domain::{PodcastChannel, PodcastChannelId, PodcastEpisode, PodcastEpisodeId};

use super::SubsonicClient;
use crate::SubsonicError;
use crate::library::{NewestPodcastsPayload, PodcastEpisodePayload, PodcastsPayload};

const PODCASTS_ENDPOINT: &str = "getPodcasts";
const NEWEST_PODCASTS_ENDPOINT: &str = "getNewestPodcasts";
const PODCAST_EPISODE_ENDPOINT: &str = "getPodcastEpisode";
const INCLUDE_EPISODES_PARAM: &str = "includeEpisodes";
const ID_PARAM: &str = "id";
const COUNT_PARAM: &str = "count";
const TRUE: &str = "true";
const FALSE: &str = "false";

impl SubsonicClient {
    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// without podcasts, or the server sends an invalid identifier.
    pub fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        Ok(self
            .call::<PodcastsPayload>(PODCASTS_ENDPOINT, &[(INCLUDE_EPISODES_PARAM, FALSE)])?
            .into_channels())
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, the channel is
    /// missing, or the server sends an invalid identifier.
    pub fn podcast_episodes(
        &self,
        channel: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        let parameters = [(ID_PARAM, channel.as_ref()), (INCLUDE_EPISODES_PARAM, TRUE)];

        self.call::<PodcastsPayload>(PODCASTS_ENDPOINT, &parameters)?
            .into_episodes()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails or the server sends an
    /// invalid identifier.
    pub fn newest_podcast_episodes(
        &self,
        count: u16,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        let count = count.to_string();

        self.call::<NewestPodcastsPayload>(NEWEST_PODCASTS_ENDPOINT, &[(COUNT_PARAM, &count)])?
            .into_episodes()
    }

    /// # Errors
    ///
    /// Returns [`SubsonicError`] when the request fails, including on servers
    /// without the `OpenSubsonic` `getPodcastEpisode` extension, or the server
    /// sends an invalid identifier.
    pub fn podcast_episode(&self, id: &PodcastEpisodeId) -> Result<PodcastEpisode, SubsonicError> {
        self.call::<PodcastEpisodePayload>(PODCAST_EPISODE_ENDPOINT, &[(ID_PARAM, id.as_ref())])?
            .into_episode()
    }
}
