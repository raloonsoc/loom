use std::time::{Duration, SystemTime};

use loom_domain::{Submission, TrackId};
use loom_subsonic::{SubsonicClient, SubsonicError};
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const SCROBBLE_PATH: &str = "/rest/scrobble";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const UNKNOWN_ERROR: &str = include_str!("../fixtures/navidrome_unknown_error_code.json");
const TRACK: &str = "tr-all-i-want";
const STARTED_AT_MILLIS: u64 = 1_765_000_000_123;

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn scrobble(server: &mut ServerGuard, query: Vec<Matcher>, body: &str) -> Mock {
    let mut matchers = vec![
        common_query_matchers(),
        Matcher::UrlEncoded("id".into(), TRACK.into()),
    ];
    matchers.extend(query);
    server
        .mock("GET", SCROBBLE_PATH)
        .match_query(Matcher::AllOf(matchers))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(body)
        .expect(1)
        .create()
}

fn started_at() -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_millis(STARTED_AT_MILLIS)
}

#[test]
fn a_played_submission_sends_the_original_start_time() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let played = scrobble(
        &mut server,
        vec![
            Matcher::UrlEncoded("submission".into(), "true".into()),
            Matcher::UrlEncoded("time".into(), STARTED_AT_MILLIS.to_string()),
        ],
        CLASSIC_PING_OK,
    );

    client.scrobble(
        &TrackId::try_from(TRACK)?,
        &Submission::Played {
            started_at: started_at(),
        },
    )?;

    played.assert();
    Ok(())
}

#[test]
fn now_playing_is_not_a_submission() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let now_playing = server
        .mock("GET", SCROBBLE_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), TRACK.into()),
            Matcher::UrlEncoded("submission".into(), "false".into()),
        ]))
        .match_request(|request| {
            token_is_valid(request.path_and_query()) && !request.path_and_query().contains("time=")
        })
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    client.scrobble(&TrackId::try_from(TRACK)?, &Submission::NowPlaying)?;

    now_playing.assert();
    Ok(())
}

#[test]
fn a_rejected_scrobble_reports_the_server_error() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let rejected = scrobble(&mut server, Vec::new(), UNKNOWN_ERROR);

    let result = client.scrobble(&TrackId::try_from(TRACK)?, &Submission::NowPlaying);

    rejected.assert();
    assert!(
        matches!(result, Err(SubsonicError::Server { .. })),
        "{result:?}"
    );
    Ok(())
}
