use loom_domain::{PodcastChannelId, PodcastEpisodeId};
use loom_subsonic::SubsonicClient;
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const CHANNELS: &str = include_str!("../fixtures/navidrome_get_podcasts.json");
const CHANNEL: &str = include_str!("../fixtures/navidrome_get_podcast_channel.json");
const NEWEST: &str = include_str!("../fixtures/navidrome_get_newest_podcasts.json");
const EPISODE: &str = include_str!("../fixtures/navidrome_get_podcast_episode.json");
const PODCASTS_PATH: &str = "/rest/getPodcasts";
const NEWEST_PATH: &str = "/rest/getNewestPodcasts";
const EPISODE_PATH: &str = "/rest/getPodcastEpisode";
const TECH_CHANNEL: &str = "ch-tech";
const NEW_EPISODE: &str = "ep-new";
const NEWEST_COUNT: u16 = 10;

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn expect(server: &mut ServerGuard, path: &str, parameters: Vec<(&str, &str)>, body: &str) -> Mock {
    let matchers = parameters
        .into_iter()
        .map(|(name, value)| Matcher::UrlEncoded(name.into(), value.into()));
    server
        .mock("GET", path)
        .match_query(Matcher::AllOf(
            std::iter::once(common_query_matchers())
                .chain(matchers)
                .collect(),
        ))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(body)
        .expect(1)
        .create()
}

#[test]
fn lists_channels_without_their_episodes() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = expect(
        &mut server,
        PODCASTS_PATH,
        vec![("includeEpisodes", "false")],
        CHANNELS,
    );

    let channels = client.podcast_channels()?;

    mock.assert();
    assert_eq!(channels.len(), 2);
    Ok(())
}

#[test]
fn lists_one_channels_episodes() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = expect(
        &mut server,
        PODCASTS_PATH,
        vec![("id", TECH_CHANNEL), ("includeEpisodes", "true")],
        CHANNEL,
    );

    let episodes = client.podcast_episodes(&PodcastChannelId::try_from(TECH_CHANNEL)?)?;

    mock.assert();
    assert_eq!(episodes.len(), 3);
    Ok(())
}

#[test]
fn lists_the_newest_episodes() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = expect(&mut server, NEWEST_PATH, vec![("count", "10")], NEWEST);

    let episodes = client.newest_podcast_episodes(NEWEST_COUNT)?;

    mock.assert();
    assert_eq!(episodes.len(), 2);
    Ok(())
}

#[test]
fn fetches_a_single_episode() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mock = expect(
        &mut server,
        EPISODE_PATH,
        vec![("id", NEW_EPISODE)],
        EPISODE,
    );

    let episode = client.podcast_episode(&PodcastEpisodeId::try_from(NEW_EPISODE)?)?;

    mock.assert();
    assert!(episode.is_downloaded());
    Ok(())
}
