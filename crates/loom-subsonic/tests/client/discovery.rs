use loom_domain::{ArtistId, TrackId, YearRange};
use loom_subsonic::{RandomSongFilter, SongCount, SubsonicClient};
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{
    PING_PATH, common_query_matchers, credentials, query_param, server_url, token_is_valid,
};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const RANDOM_SONGS_PATH: &str = "/rest/getRandomSongs";
const SIMILAR_SONGS_PATH: &str = "/rest/getSimilarSongs";
const ARTIST_SIMILAR_SONGS_PATH: &str = "/rest/getSimilarSongs2";
const TOP_SONGS_PATH: &str = "/rest/getTopSongs";
const NAVIDROME_RANDOM_SONGS: &str = include_str!("../fixtures/navidrome_get_random_songs.json");
const NAVIDROME_SIMILAR_SONGS: &str = include_str!("../fixtures/navidrome_get_similar_songs.json");
const NAVIDROME_ARTIST_SIMILAR_SONGS_WITHOUT_KEY: &str =
    include_str!("../fixtures/navidrome_get_similar_songs2_without_key.json");
const FILTER_PARAMETERS: [&str; 3] = ["genre", "fromYear", "toYear"];
const ARTIST_INFO_PATH: &str = "/rest/getArtistInfo2";
const NAVIDROME_ARTIST_INFO: &str = include_str!("../fixtures/navidrome_get_artist_info2.json");
const NAVIDROME_TOP_SONGS: &str = include_str!("../fixtures/navidrome_get_top_songs.json");

fn connect(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();

    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn expect(server: &mut ServerGuard, path: &str, query: Matcher, body: &str) -> Mock {
    server
        .mock("GET", path)
        .match_query(Matcher::AllOf(vec![common_query_matchers(), query]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(body)
        .expect(1)
        .create()
}

#[test]
fn random_songs_without_a_filter_sends_only_the_size() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let random_mock = server
        .mock("GET", RANDOM_SONGS_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("size".into(), "50".into()),
        ]))
        .match_request(|request| {
            let path_and_query = request.path_and_query();

            token_is_valid(path_and_query)
                && FILTER_PARAMETERS
                    .iter()
                    .all(|parameter| query_param(path_and_query, parameter).is_none())
        })
        .with_body(NAVIDROME_RANDOM_SONGS)
        .expect(1)
        .create();

    let tracks = client.random_songs(&RandomSongFilter::default(), SongCount::new(50)?)?;

    assert_eq!(tracks.len(), 2);
    random_mock.assert();

    Ok(())
}

#[test]
fn random_songs_sends_the_genre_and_year_filters() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let random_mock = expect(
        &mut server,
        RANDOM_SONGS_PATH,
        Matcher::AllOf(vec![
            Matcher::UrlEncoded("size".into(), "20".into()),
            Matcher::UrlEncoded("genre".into(), "Folk".into()),
            Matcher::UrlEncoded("fromYear".into(), "1970".into()),
            Matcher::UrlEncoded("toYear".into(), "1979".into()),
        ]),
        NAVIDROME_RANDOM_SONGS,
    );
    let filter = RandomSongFilter {
        genre: Some("Folk".to_owned()),
        years: Some(YearRange::new(1979, 1970)),
    };

    client.random_songs(&filter, SongCount::new(20)?)?;

    random_mock.assert();

    Ok(())
}

#[test]
fn similar_songs_sends_the_track_id_and_count() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let similar_mock = expect(
        &mut server,
        SIMILAR_SONGS_PATH,
        Matcher::AllOf(vec![
            Matcher::UrlEncoded("id".into(), "tr-all-i-want".into()),
            Matcher::UrlEncoded("count".into(), "100".into()),
        ]),
        NAVIDROME_SIMILAR_SONGS,
    );

    let tracks =
        client.similar_songs(&TrackId::try_from("tr-all-i-want")?, SongCount::new(100)?)?;

    assert_eq!(tracks.len(), 2);
    similar_mock.assert();

    Ok(())
}

#[test]
fn artist_similar_songs_returns_nothing_when_the_server_has_no_similar_data()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let similar_mock = expect(
        &mut server,
        ARTIST_SIMILAR_SONGS_PATH,
        Matcher::AllOf(vec![
            Matcher::UrlEncoded("id".into(), "ar-joni-mitchell".into()),
            Matcher::UrlEncoded("count".into(), "10".into()),
        ]),
        NAVIDROME_ARTIST_SIMILAR_SONGS_WITHOUT_KEY,
    );

    let tracks = client.artist_similar_songs(
        &ArtistId::try_from("ar-joni-mitchell")?,
        SongCount::new(10)?,
    )?;

    assert_eq!(tracks, Vec::new());
    similar_mock.assert();

    Ok(())
}

#[test]
fn top_songs_sends_the_artist_name_and_count() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let top_mock = expect(
        &mut server,
        TOP_SONGS_PATH,
        Matcher::AllOf(vec![
            Matcher::UrlEncoded("artist".into(), "Joni Mitchell".into()),
            Matcher::UrlEncoded("count".into(), "5".into()),
        ]),
        NAVIDROME_TOP_SONGS,
    );

    let tracks = client.top_songs("Joni Mitchell", SongCount::new(5)?)?;

    assert_eq!(tracks.len(), 2);
    top_mock.assert();

    Ok(())
}

#[test]
fn artist_info_sends_the_artist_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let info_mock = expect(
        &mut server,
        ARTIST_INFO_PATH,
        Matcher::UrlEncoded("id".into(), "ar-joni-mitchell".into()),
        NAVIDROME_ARTIST_INFO,
    );

    let info = client.artist_info(&ArtistId::try_from("ar-joni-mitchell")?)?;

    assert_eq!(info.similar_artists.len(), 2);
    assert!(info.biography.is_some());
    info_mock.assert();

    Ok(())
}
