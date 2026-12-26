use std::time::Duration;

use loom_domain::{
    AlbumId, PodcastChannel, PodcastChannelId, PodcastEpisode, PodcastEpisodeId, TrackId,
};
use loom_subsonic::{ErrorCode, SubsonicError};

use super::{FakeExtras, Refused};
use crate::fixtures::FakeLibrary;

pub const PODCAST_CHANNEL: &str = "Tech Weekly";
const PODCAST_CHANNEL_ID: &str = "pc-tech";
const PODCAST_EPISODE_ALBUM: &str = "album-0";
const PODCAST_EPISODE_LENGTH: Duration = Duration::from_mins(30);
const PODCAST_EPISODES: [(&str, &str, &str, Option<&str>); 3] = [
    (
        "ep-old",
        "Episode 1: Origins",
        "2026-01-01T00:00:00Z",
        Some("stream-old"),
    ),
    (
        "ep-new",
        "Episode 3: Futures",
        "2026-03-01T00:00:00Z",
        Some("stream-new"),
    ),
    (
        "ep-pending",
        "Episode 2: Present",
        "2026-02-01T00:00:00Z",
        None,
    ),
];

impl FakeExtras {
    fn podcasts_refused(&self) -> Result<(), SubsonicError> {
        if self.refused.contains(&Refused::Podcasts) {
            return Err(SubsonicError::Server {
                code: ErrorCode::Generic,
                message: None,
            });
        }
        Ok(())
    }

    pub(in super::super) fn podcast_channels(&self) -> Result<Vec<PodcastChannel>, SubsonicError> {
        self.podcasts_refused()?;
        Ok(vec![PodcastChannel {
            id: PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?,
            title: PODCAST_CHANNEL.to_owned(),
            description: None,
            cover_art: None,
        }])
    }

    pub(in super::super) fn podcast_episodes(
        &self,
        id: &PodcastChannelId,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        self.podcasts_refused()?;
        if id.as_ref() != PODCAST_CHANNEL_ID {
            return Err(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            });
        }
        let mut episodes = PODCAST_EPISODES
            .into_iter()
            .map(podcast_episode)
            .collect::<Result<Vec<_>, _>>()?;
        PodcastEpisode::sort_newest_first(&mut episodes);
        Ok(episodes)
    }

    pub(in super::super) fn newest_podcast_episodes(
        &self,
        count: u16,
    ) -> Result<Vec<PodcastEpisode>, SubsonicError> {
        let channel = PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?;
        Ok(self
            .podcast_episodes(&channel)?
            .into_iter()
            .take(usize::from(count))
            .collect())
    }

    pub(in super::super) fn podcast_episode(
        &self,
        id: &PodcastEpisodeId,
    ) -> Result<PodcastEpisode, SubsonicError> {
        let channel = PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?;
        self.podcast_episodes(&channel)?
            .into_iter()
            .find(|episode| &episode.id == id)
            .ok_or(SubsonicError::Server {
                code: ErrorCode::NotFound,
                message: None,
            })
    }
}

fn podcast_episode(
    (id, title, published, stream): (&str, &str, &str, Option<&str>),
) -> Result<PodcastEpisode, SubsonicError> {
    let track = stream
        .map(|stream| -> Result<_, SubsonicError> {
            let mut track = FakeLibrary::tracks(&AlbumId::try_from(PODCAST_EPISODE_ALBUM)?)?
                .into_iter()
                .next()
                .ok_or(SubsonicError::Server {
                    code: ErrorCode::NotFound,
                    message: None,
                })?;
            track.id = TrackId::try_from(stream)?;
            title.clone_into(&mut track.title);
            track.duration = Some(PODCAST_EPISODE_LENGTH);
            Ok(track)
        })
        .transpose()?;
    Ok(PodcastEpisode {
        id: PodcastEpisodeId::try_from(id)?,
        channel: Some(PodcastChannelId::try_from(PODCAST_CHANNEL_ID)?),
        title: title.to_owned(),
        published: published.parse().ok(),
        duration: Some(PODCAST_EPISODE_LENGTH),
        track,
    })
}
