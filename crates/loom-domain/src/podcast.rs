use std::cmp::Reverse;
use std::time::Duration;

use jiff::Timestamp;

use crate::id::{CoverArtId, PodcastChannelId, PodcastEpisodeId};
use crate::library::Track;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodcastChannel {
    pub id: PodcastChannelId,
    pub title: String,
    pub description: Option<String>,
    pub cover_art: Option<CoverArtId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PodcastEpisode {
    pub id: PodcastEpisodeId,
    pub channel: Option<PodcastChannelId>,
    pub title: String,
    pub published: Option<Timestamp>,
    pub duration: Option<Duration>,
    pub track: Option<Track>,
}

impl PodcastEpisode {
    #[must_use]
    pub const fn is_downloaded(&self) -> bool {
        self.track.is_some()
    }

    pub fn sort_newest_first(episodes: &mut [Self]) {
        episodes.sort_by_key(|episode| Reverse(episode.published));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::IdError;

    fn episode(
        id: &str,
        published: Option<&str>,
    ) -> Result<PodcastEpisode, Box<dyn std::error::Error>> {
        Ok(PodcastEpisode {
            id: PodcastEpisodeId::try_from(id)?,
            channel: None,
            title: id.to_owned(),
            published: published.map(str::parse).transpose()?,
            duration: None,
            track: None,
        })
    }

    #[test]
    fn sorts_episodes_newest_first_with_undated_ones_last() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut episodes = vec![
            episode("old", Some("2026-01-01T00:00:00Z"))?,
            episode("undated", None)?,
            episode("new", Some("2026-12-01T00:00:00Z"))?,
        ];

        PodcastEpisode::sort_newest_first(&mut episodes);

        let order = episodes
            .iter()
            .map(|episode| episode.id.as_ref())
            .collect::<Vec<_>>();
        assert_eq!(order, ["new", "old", "undated"]);
        Ok(())
    }

    #[test]
    fn an_episode_without_a_stream_is_not_downloaded() -> Result<(), IdError> {
        let episode = PodcastEpisode {
            id: PodcastEpisodeId::try_from("ep-1")?,
            channel: None,
            title: String::new(),
            published: None,
            duration: None,
            track: None,
        };

        assert!(!episode.is_downloaded());
        Ok(())
    }
}
