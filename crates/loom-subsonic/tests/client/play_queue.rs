use std::time::Duration;

use loom_domain::{
    ArtistCredits, Favorite, Rating, ReplayGain, SavedQueue, Track, TrackFormat, TrackId,
    TrackOrigin,
};
use loom_subsonic::SubsonicClient;
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const SAVE_PATH: &str = "/rest/savePlayQueue";
const SAVE_BY_INDEX_PATH: &str = "/rest/savePlayQueueByIndex";
const LOAD_PATH: &str = "/rest/getPlayQueue";
const LOAD_BY_INDEX_PATH: &str = "/rest/getPlayQueueByIndex";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const INDEX_QUEUE_EXTENSIONS: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions_index_queue.json");
const PLAY_QUEUE: &str = include_str!("../fixtures/navidrome_get_play_queue.json");
const PLAY_QUEUE_BY_INDEX: &str =
    include_str!("../fixtures/navidrome_get_play_queue_by_index.json");
const EMPTY_PLAY_QUEUE: &str = include_str!("../fixtures/navidrome_get_play_queue_empty.json");
const REPEATED: &str = "tr-a-case-of-you";
const OTHER: &str = "tr-all-i-want";
const POSITION: Duration = Duration::from_secs(135);
const POSITION_MILLIS: &str = "135000";
const SECOND_COPY: usize = 2;

fn classic(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn index_based(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(NAVIDROME_PING_OK)
        .create();
    server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .with_body(INDEX_QUEUE_EXTENSIONS)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn track(id: &str) -> Result<Track, Box<dyn std::error::Error>> {
    Ok(Track {
        id: TrackId::try_from(id)?,
        title: id.to_owned(),
        album: None,
        album_id: None,
        artists: ArtistCredits::default(),
        album_artists: ArtistCredits::default(),
        contributors: Vec::new(),
        track_number: None,
        disc_number: None,
        year: None,
        genre: None,
        duration: None,
        cover_art: None,
        rating: Rating::Unrated,
        favorite: Favorite::Unstarred,
        replay_gain: ReplayGain::default(),
        format: TrackFormat::default(),
        last_played: None,
        origin: TrackOrigin::Library,
    })
}

fn repeated_queue() -> Result<SavedQueue, Box<dyn std::error::Error>> {
    Ok(SavedQueue::new(
        vec![track(REPEATED)?, track(OTHER)?, track(REPEATED)?],
        SECOND_COPY,
        POSITION,
    )?)
}

fn ids_in_order(path_and_query: &str) -> bool {
    let ids: Vec<&str> = path_and_query
        .split_once('?')
        .map_or_else(Default::default, |(_, query)| query)
        .split('&')
        .filter_map(|pair| pair.strip_prefix("id="))
        .collect();
    ids == [REPEATED, OTHER, REPEATED]
}

fn save(server: &mut ServerGuard, path: &str, current: Matcher) -> Mock {
    server
        .mock("GET", path)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            current,
            Matcher::UrlEncoded("position".into(), POSITION_MILLIS.into()),
        ]))
        .match_request(|request| {
            token_is_valid(request.path_and_query()) && ids_in_order(request.path_and_query())
        })
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create()
}

fn load(server: &mut ServerGuard, path: &str, body: &str) -> Mock {
    server
        .mock("GET", path)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(body)
        .expect(1)
        .create()
}

#[test]
fn an_index_based_server_keeps_the_second_copy_of_a_repeated_track_current()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = index_based(&mut server)?;
    let saved = save(
        &mut server,
        SAVE_BY_INDEX_PATH,
        Matcher::UrlEncoded("currentIndex".into(), SECOND_COPY.to_string()),
    );
    let loaded = load(&mut server, LOAD_BY_INDEX_PATH, PLAY_QUEUE_BY_INDEX);

    client.save_play_queue(&repeated_queue()?)?;
    let restored = client.play_queue()?.ok_or("no queue restored")?;

    saved.assert();
    loaded.assert();
    assert_eq!(restored.current(), SECOND_COPY);
    assert_eq!(restored.position, POSITION);
    assert_eq!(restored.tracks().len(), 3);
    Ok(())
}

#[test]
fn a_classic_server_saves_the_current_track_by_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = classic(&mut server)?;
    let saved = save(
        &mut server,
        SAVE_PATH,
        Matcher::UrlEncoded("current".into(), REPEATED.into()),
    );

    client.save_play_queue(&repeated_queue()?)?;

    saved.assert();
    Ok(())
}

#[test]
fn a_classic_server_restores_the_first_track_with_the_current_id()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = classic(&mut server)?;
    let loaded = load(&mut server, LOAD_PATH, PLAY_QUEUE);

    let restored = client.play_queue()?.ok_or("no queue restored")?;

    loaded.assert();
    assert_eq!(restored.current(), 0);
    assert_eq!(restored.position, POSITION);
    assert_eq!(
        restored.tracks().get(1).map(|track| track.id.as_ref()),
        Some(OTHER)
    );
    Ok(())
}

#[test]
fn an_empty_server_queue_restores_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = classic(&mut server)?;
    let loaded = load(&mut server, LOAD_PATH, EMPTY_PLAY_QUEUE);

    let restored = client.play_queue()?;

    loaded.assert();
    assert_eq!(restored, None);
    Ok(())
}
