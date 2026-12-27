use loom_domain::{
    ArtistCredits, CreditedArtist, Favorite, Lyrics, Rating, ReplayGain, Track, TrackFormat,
    TrackId, TrackOrigin,
};
use loom_subsonic::SubsonicClient;
use mockito::Matcher;

use crate::support::{
    PING_PATH, body_token_is_valid, common_query_matchers, credentials, server_url, token_is_valid,
};

const EXTENSIONS_PATH: &str = "/rest/getOpenSubsonicExtensions";
const LYRICS_BY_SONG_ID_PATH: &str = "/rest/getLyricsBySongId";
const LYRICS_PATH: &str = "/rest/getLyrics";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PING_OK: &str = include_str!("../fixtures/navidrome_ping_ok.json");
const NAVIDROME_EXTENSIONS: &str =
    include_str!("../fixtures/navidrome_open_subsonic_extensions.json");
const NAVIDROME_LYRICS: &str = include_str!("../fixtures/navidrome_get_lyrics_by_song_id.json");
const NAVIDROME_ENHANCED_LYRICS: &str =
    include_str!("../fixtures/navidrome_get_lyrics_by_song_id_enhanced.json");
const GONIC_LYRICS: &str = include_str!("../fixtures/gonic_get_lyrics.json");
const TRACK_ID: &str = "tr-all-i-want";
const TITLE: &str = "All I Want";
const ARTIST: &str = "Joni Mitchell";

fn track() -> Result<Track, loom_domain::IdError> {
    Ok(Track {
        id: TrackId::try_from(TRACK_ID)?,
        title: TITLE.to_owned(),
        album: None,
        album_id: None,
        artists: ArtistCredits::from(CreditedArtist {
            id: None,
            name: ARTIST.to_owned(),
        }),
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

#[test]
fn a_server_without_song_lyrics_is_asked_by_artist_and_title()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let by_song_id = server
        .mock("GET", LYRICS_BY_SONG_ID_PATH)
        .match_query(Matcher::Any)
        .expect(0)
        .create();
    let classic = server
        .mock("GET", LYRICS_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("artist".into(), ARTIST.into()),
            Matcher::UrlEncoded("title".into(), TITLE.into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(GONIC_LYRICS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let lyrics = client.lyrics(&track()?)?;

    assert!(matches!(lyrics, Some(Lyrics::Plain(_))));
    ping.assert();
    by_song_id.assert();
    classic.assert();

    Ok(())
}

#[test]
fn a_server_with_song_lyrics_is_asked_by_song_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(NAVIDROME_PING_OK)
        .expect(1)
        .create();
    let extensions = server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .with_body(NAVIDROME_EXTENSIONS)
        .expect(1)
        .create();
    let classic = server.mock("POST", LYRICS_PATH).expect(0).create();
    let by_song_id = server
        .mock("POST", LYRICS_BY_SONG_ID_PATH)
        .match_body(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), TRACK_ID.into()),
        ]))
        .match_request(body_token_is_valid)
        .with_body(NAVIDROME_LYRICS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let lyrics = client.lyrics(&track()?)?;

    assert!(matches!(lyrics, Some(Lyrics::Synced(_))));
    ping.assert();
    extensions.assert();
    classic.assert();
    by_song_id.assert();

    Ok(())
}

fn asks_for_word_times(versions: &str) -> Result<bool, Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(NAVIDROME_PING_OK)
        .create();
    server
        .mock("GET", EXTENSIONS_PATH)
        .match_query(common_query_matchers())
        .with_body(format!(
            r#"{{"subsonic-response":{{"status":"ok","version":"1.16.1","openSubsonic":true,"openSubsonicExtensions":[{{"name":"formPost","versions":[1]}},{{"name":"songLyrics","versions":{versions}}}]}}}}"#
        ))
        .create();
    let enhanced = server
        .mock("POST", LYRICS_BY_SONG_ID_PATH)
        .match_body(Matcher::UrlEncoded("enhanced".into(), "true".into()))
        .with_body(NAVIDROME_ENHANCED_LYRICS)
        .create();
    let plain = server
        .mock("POST", LYRICS_BY_SONG_ID_PATH)
        .with_body(NAVIDROME_LYRICS)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    client.lyrics(&track()?)?;

    assert_ne!(plain.matched(), enhanced.matched());
    Ok(enhanced.matched())
}

#[test]
fn only_a_server_with_word_timed_lyrics_is_asked_for_them() -> Result<(), Box<dyn std::error::Error>>
{
    assert!(asks_for_word_times("[1, 2]")?);
    assert!(!asks_for_word_times("[1]")?);

    Ok(())
}
