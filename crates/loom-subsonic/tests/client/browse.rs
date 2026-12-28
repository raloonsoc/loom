use loom_domain::{AlbumId, ArtistId, CoverArtId, HomeShelf, TrackId, YearRange};
use loom_subsonic::{AlbumListType, Page, SubsonicClient};
use mockito::{Matcher, ServerGuard};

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
const HTTP_OK: usize = 200;
const HTTP_SERVER_ERROR: usize = 500;
const SHELF_SIZE: u16 = 12;
const GENRES_PATH: &str = "/rest/getGenres";
const NAVIDROME_GENRES: &str = include_str!("../fixtures/navidrome_get_genres.json");
const SCAN_STATUS_PATH: &str = "/rest/getScanStatus";
const NAVIDROME_SCAN_STATUS: &str = include_str!("../fixtures/navidrome_get_scan_status.json");
const HTTP_NOT_FOUND: usize = 404;
const SONG_PATH: &str = "/rest/getSong";
const NAVIDROME_SONG: &str = include_str!("../fixtures/navidrome_get_song.json");
const LIBRARY_TRACKS: u64 = 12_482;

fn connect(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();

    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

fn expect_album_list(server: &mut ServerGuard, parameters: Vec<Matcher>) -> mockito::Mock {
    server
        .mock("GET", ALBUM_LIST_PATH)
        .match_query(Matcher::AllOf(
            [vec![common_query_matchers()], parameters].concat(),
        ))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_ALBUM_LIST)
        .expect(1)
        .create()
}

fn year_list_parameters() -> Vec<Matcher> {
    vec![
        Matcher::UrlEncoded("type".into(), "byYear".into()),
        Matcher::UrlEncoded("fromYear".into(), "1970".into()),
        Matcher::UrlEncoded("toYear".into(), "1979".into()),
        Matcher::UrlEncoded("size".into(), "50".into()),
        Matcher::UrlEncoded("offset".into(), "0".into()),
    ]
}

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
    let albums = client.album_list(&AlbumListType::AlphabeticalByName, Page::new(2, 40)?)?;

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

#[test]
fn year_list_sends_the_year_range() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let albums_mock = expect_album_list(&mut server, year_list_parameters());

    let albums = client.album_list(
        &AlbumListType::ByYear(YearRange::new(1970, 1979)),
        Page::new(50, 0)?,
    )?;

    assert_eq!(albums.len(), 2);
    albums_mock.assert();

    Ok(())
}

#[test]
fn year_list_sends_a_reversed_range_in_ascending_order() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let albums_mock = expect_album_list(&mut server, year_list_parameters());

    client.album_list(
        &AlbumListType::ByYear(YearRange::new(1979, 1970)),
        Page::new(50, 0)?,
    )?;

    albums_mock.assert();

    Ok(())
}

#[test]
fn genre_list_sends_the_genre_name() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let albums_mock = expect_album_list(
        &mut server,
        vec![
            Matcher::UrlEncoded("type".into(), "byGenre".into()),
            Matcher::UrlEncoded("genre".into(), "Indie Rock".into()),
            Matcher::UrlEncoded("size".into(), "20".into()),
            Matcher::UrlEncoded("offset".into(), "60".into()),
        ],
    );

    client.album_list(
        &AlbumListType::ByGenre("Indie Rock".to_owned()),
        Page::new(20, 60)?,
    )?;

    albums_mock.assert();

    Ok(())
}

#[test]
fn genres_lists_every_genre_on_the_server() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let genres_mock = server
        .mock("GET", GENRES_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_GENRES)
        .expect(1)
        .create();

    let genres = client.genres()?;

    assert_eq!(
        genres
            .iter()
            .map(|genre| genre.name.as_str())
            .collect::<Vec<_>>(),
        ["Folk", "Indie Rock"]
    );
    genres_mock.assert();

    Ok(())
}

fn serve_shelf(server: &mut ServerGuard, list_type: &str, status: usize) -> mockito::Mock {
    server
        .mock("GET", ALBUM_LIST_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("type".into(), list_type.into()),
        ]))
        .with_status(status)
        .with_body(NAVIDROME_ALBUM_LIST)
        .create()
}

#[test]
fn a_failing_home_shelf_does_not_hold_back_the_others() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let shelves = [
        (HomeShelf::RecentlyPlayed, "recent", HTTP_OK),
        (HomeShelf::RecentlyAdded, "newest", HTTP_OK),
        (HomeShelf::MostPlayed, "frequent", HTTP_SERVER_ERROR),
    ];
    let _mocks = shelves.map(|(_, list_type, status)| serve_shelf(&mut server, list_type, status));
    let page = Page::new(SHELF_SIZE, 0)?;

    let delivered = std::thread::scope(|scope| {
        shelves
            .map(|(shelf, _, _)| {
                let client = &client;
                scope.spawn(move || (shelf, client.album_list(&shelf.into(), page)))
            })
            .map(|fetch| fetch.join().ok())
    });

    let loaded = delivered
        .iter()
        .flatten()
        .filter_map(|(shelf, albums)| albums.as_ref().ok().map(|albums| (*shelf, albums.len())))
        .collect::<Vec<_>>();
    assert_eq!(
        loaded,
        [
            (HomeShelf::RecentlyPlayed, 2),
            (HomeShelf::RecentlyAdded, 2)
        ]
    );

    Ok(())
}

#[test]
fn track_count_reads_the_scan_status() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let scan_mock = server
        .mock("GET", SCAN_STATUS_PATH)
        .match_query(common_query_matchers())
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(NAVIDROME_SCAN_STATUS)
        .expect(1)
        .create();

    let count = client.track_count()?;

    assert_eq!(count.map(|count| count.0.get()), Some(LIBRARY_TRACKS));
    scan_mock.assert();

    Ok(())
}

#[test]
fn track_count_fails_on_a_server_without_scan_status() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    server
        .mock("GET", SCAN_STATUS_PATH)
        .match_query(common_query_matchers())
        .with_status(HTTP_NOT_FOUND)
        .create();

    assert!(client.track_count().is_err());

    Ok(())
}

#[test]
fn a_song_is_fetched_by_its_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connect(&mut server)?;
    let request = server
        .mock("GET", SONG_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), "tr-1".into()),
        ]))
        .with_body(NAVIDROME_SONG)
        .expect(1)
        .create();

    let song = client.song(&TrackId::try_from("tr-1")?)?;

    request.assert();
    assert_eq!(song.id, TrackId::try_from("tr-1")?);
    assert_eq!(song.title, "Blue in Green");
    Ok(())
}
