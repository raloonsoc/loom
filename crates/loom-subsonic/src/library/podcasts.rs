use std::time::Duration;

use loom_domain::{
    CoverArtId, PodcastChannel, PodcastChannelId, PodcastEpisode, PodcastEpisodeId, Track, TrackId,
    TrackOrigin,
};
use serde::Deserialize;

use super::{SongPayload, last_played};
use crate::SubsonicError;

const DOWNLOADED_STATUS: &str = "completed";

#[derive(Debug, Deserialize)]
pub(crate) struct PodcastsPayload {
    podcasts: Option<Channels>,
}

#[derive(Debug, Deserialize)]
struct Channels {
    #[serde(default)]
    channel: Vec<ChannelPayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ChannelPayload {
    id: String,
    title: Option<String>,
    url: Option<String>,
    description: Option<String>,
    cover_art: Option<String>,
    #[serde(default)]
    episode: Vec<EpisodePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct NewestPodcastsPayload {
    newest_podcasts: Option<Episodes>,
}

#[derive(Debug, Deserialize)]
struct Episodes {
    #[serde(default)]
    episode: Vec<EpisodePayload>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct PodcastEpisodePayload {
    podcast_episode: EpisodePayload,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EpisodePayload {
    stream_id: Option<String>,
    channel_id: Option<String>,
    publish_date: Option<String>,
    status: Option<String>,
    #[serde(flatten)]
    song: SongPayload,
}

impl PodcastsPayload {
    pub(crate) fn into_channels(self) -> Vec<PodcastChannel> {
        self.channels().map(|(channel, _)| channel).collect()
    }

    pub(crate) fn into_episodes(self) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        let mut episodes = self
            .podcasts
            .into_iter()
            .flat_map(|channels| channels.channel)
            .flat_map(|channel| channel.episode)
            .map(PodcastEpisode::try_from)
            .collect::<Result<Vec<_>, _>>()?;
        PodcastEpisode::sort_newest_first(&mut episodes);
        Ok(episodes)
    }

    fn channels(self) -> impl Iterator<Item = (PodcastChannel, Vec<EpisodePayload>)> {
        self.podcasts
            .into_iter()
            .flat_map(|channels| channels.channel)
            .filter_map(|payload| {
                let id = PodcastChannelId::try_from(payload.id)
                    .inspect_err(|error| tracing::warn!(%error, "skipping a podcast without an id"))
                    .ok()?;
                let title = payload
                    .title
                    .or(payload.url)
                    .unwrap_or_else(|| id.to_string());
                let channel = PodcastChannel {
                    id,
                    title,
                    description: payload.description.filter(|text| !text.is_empty()),
                    cover_art: payload
                        .cover_art
                        .and_then(|cover| CoverArtId::try_from(cover).ok()),
                };
                Some((channel, payload.episode))
            })
    }
}

impl NewestPodcastsPayload {
    pub(crate) fn into_episodes(self) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.newest_podcasts
            .into_iter()
            .flat_map(|episodes| episodes.episode)
            .map(PodcastEpisode::try_from)
            .collect()
    }
}

impl PodcastEpisodePayload {
    pub(crate) fn into_episode(self) -> Result<PodcastEpisode, SubsonicError> {
        PodcastEpisode::try_from(self.podcast_episode)
    }
}

impl TryFrom<EpisodePayload> for PodcastEpisode {
    type Error = SubsonicError;

    fn try_from(payload: EpisodePayload) -> Result<Self, Self::Error> {
        let EpisodePayload {
            stream_id,
            channel_id,
            publish_date,
            status,
            song,
        } = payload;
        let id = PodcastEpisodeId::try_from(song.id.clone())?;
        let title = song.title.clone();
        let published = last_played(publish_date.as_deref());
        let duration = song.duration.map(Duration::from_secs);
        let downloaded = status.as_deref() == Some(DOWNLOADED_STATUS);
        let track = match (downloaded, stream_id) {
            (true, Some(stream_id)) => Some(Track {
                id: TrackId::try_from(stream_id)?,
                origin: TrackOrigin::Podcast,
                ..Track::try_from(song)?
            }),
            _ => None,
        };
        Ok(Self {
            id,
            channel: channel_id.map(PodcastChannelId::try_from).transpose()?,
            title,
            published,
            duration,
            track,
        })
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::{PodcastChannel, PodcastEpisode, TrackOrigin};

    use super::{NewestPodcastsPayload, PodcastEpisodePayload, PodcastsPayload};
    use crate::{SubsonicError, parse_response};

    const CHANNELS: &str = include_str!("../../tests/fixtures/navidrome_get_podcasts.json");
    const CHANNEL: &str = include_str!("../../tests/fixtures/navidrome_get_podcast_channel.json");
    const NEWEST: &str = include_str!("../../tests/fixtures/navidrome_get_newest_podcasts.json");
    const EPISODE: &str = include_str!("../../tests/fixtures/navidrome_get_podcast_episode.json");
    const WITHOUT_PODCASTS: &str = r#"{"subsonic-response":{"status":"ok","version":"1.16.1"}}"#;

    fn channels(fixture: &str) -> Result<Vec<PodcastChannel>, SubsonicError> {
        Ok(parse_response::<PodcastsPayload>(fixture)?.into_channels())
    }

    fn summary(episodes: &[PodcastEpisode]) -> Vec<(&str, Option<&str>)> {
        episodes
            .iter()
            .map(|episode| {
                (
                    episode.id.as_ref(),
                    episode.track.as_ref().map(|track| track.id.as_ref()),
                )
            })
            .collect()
    }

    #[test]
    fn lists_channels_with_their_titles_and_covers() -> Result<(), SubsonicError> {
        let channels = channels(CHANNELS)?;

        let titles = channels
            .iter()
            .map(|channel| channel.title.as_str())
            .collect::<Vec<_>>();
        assert_eq!(titles, ["Tech Talk", "History Hour"]);
        assert_eq!(
            channels
                .first()
                .and_then(|channel| channel.cover_art.as_ref())
                .map(AsRef::as_ref),
            Some("pc-ch-tech")
        );

        Ok(())
    }

    #[test]
    fn plays_only_downloaded_episodes_from_their_stream_id_newest_first()
    -> Result<(), SubsonicError> {
        let episodes = parse_response::<PodcastsPayload>(CHANNEL)?.into_episodes()?;

        assert_eq!(
            summary(&episodes),
            [
                ("ep-new", None),
                ("ep-old", Some("so-ep-old")),
                ("ep-skipped", None),
            ]
        );

        Ok(())
    }

    #[test]
    fn reads_the_newest_episodes_across_channels() -> Result<(), SubsonicError> {
        let episodes = parse_response::<NewestPodcastsPayload>(NEWEST)?.into_episodes()?;

        assert_eq!(
            summary(&episodes),
            [("ep-new", None), ("ep-old", Some("so-ep-old"))]
        );

        Ok(())
    }

    #[test]
    fn marks_the_track_of_an_episode_as_a_podcast() -> Result<(), SubsonicError> {
        let episode = parse_response::<PodcastEpisodePayload>(EPISODE)?.into_episode()?;

        assert_eq!(
            episode.track.map(|track| track.origin),
            Some(TrackOrigin::Podcast)
        );

        Ok(())
    }

    #[test]
    fn reads_a_single_downloaded_episode() -> Result<(), SubsonicError> {
        let episode = parse_response::<PodcastEpisodePayload>(EPISODE)?.into_episode()?;

        assert_eq!(episode.duration, Some(std::time::Duration::from_mins(40)));
        assert_eq!(
            episode.track.as_ref().map(|track| track.id.as_ref()),
            Some("so-ep-new")
        );
        assert!(episode.published.is_some());

        Ok(())
    }

    #[test]
    fn a_server_without_podcasts_lists_no_channels() -> Result<(), SubsonicError> {
        assert_eq!(channels(WITHOUT_PODCASTS)?, Vec::new());

        Ok(())
    }
}
