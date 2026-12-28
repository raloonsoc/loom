use loom_domain::{MusicFolderId, SearchQuery};
use loom_subsonic::{Page, SearchPages, SubsonicClient};
use mockito::{Matcher, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const SEARCH_PATH: &str = "/rest/search3";
const NAVIDROME_SEARCH: &str = include_str!("../fixtures/navidrome_search3.json");
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const GONIC_WITHOUT_SONG: &str = include_str!("../fixtures/gonic_search3_without_song.json");

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[test]
fn search_sends_the_trimmed_query_and_independent_pages() -> Result<(), Box<dyn std::error::Error>>
{
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let search = server
        .mock("GET", SEARCH_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("query".into(), "joni mitchell".into()),
            Matcher::UrlEncoded("artistCount".into(), "5".into()),
            Matcher::UrlEncoded("artistOffset".into(), "0".into()),
            Matcher::UrlEncoded("albumCount".into(), "10".into()),
            Matcher::UrlEncoded("albumOffset".into(), "20".into()),
            Matcher::UrlEncoded("songCount".into(), "50".into()),
            Matcher::UrlEncoded("songOffset".into(), "100".into()),
        ]))
        .match_request(|request| token_is_valid(request.path_and_query()))
        .with_body(GONIC_WITHOUT_SONG)
        .expect(1)
        .create();

    let items = client.search(
        &SearchQuery::try_from("  joni mitchell ")?,
        SearchPages {
            artists: Page::new(5, 0)?,
            albums: Page::new(10, 20)?,
            tracks: Page::new(50, 100)?,
        },
    )?;

    search.assert();
    assert_eq!(items.albums.len(), 1);
    assert_eq!(items.tracks, Vec::new());
    Ok(())
}

#[test]
fn listing_songs_sends_an_empty_search_for_one_page_of_songs_only()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let search = server
        .mock("GET", SEARCH_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("query".into(), String::new()),
            Matcher::UrlEncoded("artistCount".into(), "0".into()),
            Matcher::UrlEncoded("albumCount".into(), "0".into()),
            Matcher::UrlEncoded("songCount".into(), "500".into()),
            Matcher::UrlEncoded("songOffset".into(), "1000".into()),
            Matcher::UrlEncoded("musicFolderId".into(), "2".into()),
        ]))
        .with_body(NAVIDROME_SEARCH)
        .expect(1)
        .create();
    client.set_music_folder(Some(MusicFolderId::try_from("2")?));

    let songs = client.songs(Page::new(500, 1000)?)?;

    search.assert();
    assert_eq!(songs.len(), 1);
    Ok(())
}
