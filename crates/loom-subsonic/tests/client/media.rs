use std::error::Error;
use std::num::NonZeroU32;

use loom_domain::{CoverArtId, TrackId};
use loom_subsonic::SubsonicClient;
use mockito::Matcher;

use crate::support::{
    API_VERSION, CLIENT_NAME, PASSWORD, PING_PATH, USERNAME, common_query_matchers, credentials,
    hex_encode, query_param, server_url, token_is_valid,
};

const STREAM_PATH: &str = "/rest/stream";
const COVER_ART_PATH: &str = "/rest/getCoverArt";
const TRACK_ID: &str = "tr-42";
const COVER_ART_ID: &str = "ca-7";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const TOKEN_AUTHENTICATION_NOT_SUPPORTED: &str =
    include_str!("../fixtures/airsonic_token_authentication_not_supported.json");

#[test]
fn stream_url_exposes_authentication_but_redacts_it_in_display_and_debug()
-> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let url = client.stream_url(&TrackId::try_from(TRACK_ID)?)?;
    let exposed = url.expose();

    assert!(exposed.contains(&format!("id={TRACK_ID}")));
    assert!(exposed.contains("u=alice"));
    let salt = query_param(&exposed, "s").ok_or("exposed URL is missing the salt")?;
    let token = query_param(&exposed, "t").ok_or("exposed URL is missing the token")?;

    for rendered in [url.to_string(), format!("{url:?}")] {
        assert!(rendered.contains("[REDACTED]"));
        assert!(rendered.contains(&format!("id={TRACK_ID}")));
        assert!(!rendered.contains(salt));
        assert!(!rendered.contains(token));
        assert!(!rendered.contains(USERNAME));
        assert!(!rendered.contains(PASSWORD));
    }

    ping.assert();

    Ok(())
}

#[test]
fn stream_url_fetches_from_a_server_that_validates_the_token_and_track()
-> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let stream = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("u".into(), USERNAME.into()),
            Matcher::UrlEncoded("v".into(), API_VERSION.into()),
            Matcher::UrlEncoded("c".into(), CLIENT_NAME.into()),
            Matcher::UrlEncoded("id".into(), TRACK_ID.into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body("audio-bytes")
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let url = client.stream_url(&TrackId::try_from(TRACK_ID)?)?;
    let mut response = ureq::get(&url.expose()).call()?;
    let body = response.body_mut().read_to_string()?;

    assert_eq!(body, "audio-bytes");
    ping.assert();
    stream.assert();

    Ok(())
}

#[test]
fn legacy_password_stream_url_redacts_the_password() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let token_ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(TOKEN_AUTHENTICATION_NOT_SUPPORTED)
        .expect(1)
        .create();
    let legacy_ping = server
        .mock("GET", PING_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("u".into(), USERNAME.into()),
            Matcher::UrlEncoded(
                "p".into(),
                format!("enc:{}", hex_encode(PASSWORD.as_bytes())),
            ),
        ]))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let url = client.stream_url(&TrackId::try_from(TRACK_ID)?)?;
    let exposed = url.expose();
    let encoded_password = hex_encode(PASSWORD.as_bytes());

    assert!(query_param(&exposed, "p").is_some());
    for rendered in [url.to_string(), format!("{url:?}")] {
        assert!(rendered.contains("[REDACTED]"));
        assert!(!rendered.contains(&encoded_password));
        assert!(!rendered.contains("enc"));
        assert!(!rendered.contains(PASSWORD));
    }

    token_ping.assert();
    legacy_ping.assert();

    Ok(())
}

#[test]
fn cover_art_url_includes_the_size_only_when_requested() -> Result<(), Box<dyn Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let cover_art_id = CoverArtId::try_from(COVER_ART_ID)?;

    let without_size = client.cover_art_url(&cover_art_id, None)?.expose();
    assert!(without_size.contains(&format!("{COVER_ART_PATH}?")));
    assert!(without_size.contains(&format!("id={COVER_ART_ID}")));
    assert!(!without_size.contains("size="));

    let size = NonZeroU32::new(256).ok_or("size must be non-zero")?;
    let with_size = client.cover_art_url(&cover_art_id, Some(size))?.expose();
    assert!(with_size.contains(&format!("id={COVER_ART_ID}")));
    assert!(with_size.contains("size=256"));

    ping.assert();

    Ok(())
}
