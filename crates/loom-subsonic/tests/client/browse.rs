use loom_domain::{AlbumId, ArtistId, CoverArtId};
use loom_subsonic::{AlbumListType, Page, SubsonicClient};
use mockito::Matcher;

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const ARTISTS_PATH: &str = "/rest/getArtists";
const ALBUM_LIST_PATH: &str = "/rest/getAlbumList2";
const ALBUM_PATH: &str = "/rest/getAlbum";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_ARTISTS: &str = include_str!("../fixtures/navidrome_get_artists.json");
const NAVIDROME_ALBUM_LIST: &str = include_str!("../fixtures/navidrome_album_list2.json");
const NAVIDROME_ALBUM: &str = include_str!("../fixtures/navidrome_get_album.json");
const ARTIST_PATH: &str = "/rest/getArtist";
const NAVIDROME_ARTIST: &str = include_str!("../fixtures/navidrome_get_artist.json");

#[test]
fn flattens_artists_across_index_entries() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let artists_mock = server
        .mock("GET", ARTISTS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ARTISTS)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let artists = client.artists()?;

    assert_eq!(artists.len(), 3);
    assert_eq!(artists[0].name, "ABBA");
    assert_eq!(artists[2].name, "Beach House");
    ping.assert();
    artists_mock.assert();

    Ok(())
}

#[test]
fn album_list_sends_type_size_and_offset() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let albums_mock = server
        .mock("GET", ALBUM_LIST_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("type".into(), "alphabeticalByName".into()),
            Matcher::UrlEncoded("size".into(), "2".into()),
            Matcher::UrlEncoded("offset".into(), "40".into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ALBUM_LIST)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let albums = client.album_list(AlbumListType::AlphabeticalByName, Page::new(2, 40)?)?;

    assert_eq!(albums.len(), 2);
    assert_eq!(albums[0].name, "Blue");
    ping.assert();
    albums_mock.assert();

    Ok(())
}

#[test]
fn album_sends_the_album_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let ping = server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();
    let album_mock = server
        .mock("GET", ALBUM_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), "al-blue".into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ALBUM)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let album = client.album(&AlbumId::try_from("al-blue")?)?;

    assert_eq!(album.album.name, "Blue");
    assert_eq!(album.tracks.len(), 2);
    ping.assert();
    album_mock.assert();

    Ok(())
}

#[test]
fn artist_sends_the_artist_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    let artist_mock = server
        .mock("GET", ARTIST_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), "ar-joni-mitchell".into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ARTIST)
        .expect(1)
        .create();

    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let artist = client
        .artist(&ArtistId::try_from("ar-joni-mitchell")?)?
        .artist;

    assert_eq!(
        artist.cover_art,
        Some(CoverArtId::try_from("ar-joni-mitchell")?)
    );
    artist_mock.assert();

    Ok(())
}
