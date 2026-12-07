use loom_domain::{DirectoryId, MusicFolderId, SearchQuery};
use loom_subsonic::{
    AlbumListType, Page, RandomSongFilter, SearchPages, SongCount, SubsonicClient,
};
use mockito::{Matcher, Mock, ServerGuard};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url, token_is_valid};

const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_FOLDERS: &str = include_str!("../fixtures/navidrome_get_music_folders.json");
const NAVIDROME_ALBUM_LIST: &str = include_str!("../fixtures/navidrome_album_list2.json");
const NAVIDROME_ARTISTS: &str = include_str!("../fixtures/navidrome_get_artists.json");
const NAVIDROME_SEARCH: &str = include_str!("../fixtures/navidrome_search3.json");
const NAVIDROME_RANDOM_SONGS: &str = include_str!("../fixtures/navidrome_get_random_songs.json");
const NAVIDROME_INDEXES: &str = include_str!("../fixtures/navidrome_get_indexes.json");
const NAVIDROME_DIRECTORY: &str = include_str!("../fixtures/navidrome_get_music_directory.json");
const FOLDERS_PATH: &str = "/rest/getMusicFolders";
const INDEXES_PATH: &str = "/rest/getIndexes";
const DIRECTORY_PATH: &str = "/rest/getMusicDirectory";
const JONI_DIRECTORY: &str = "dir-joni";
const ALBUM_LIST_PATH: &str = "/rest/getAlbumList2";
const ARTISTS_PATH: &str = "/rest/getArtists";
const SEARCH_PATH: &str = "/rest/search3";
const RANDOM_SONGS_PATH: &str = "/rest/getRandomSongs";
const FOLDER_PARAM: &str = "musicFolderId";
const AUDIOBOOKS: &str = "2";
const PAGE_SIZE: u16 = 10;
const SONG_COUNT: u16 = 20;

fn connected(server: &mut ServerGuard) -> Result<SubsonicClient, Box<dyn std::error::Error>> {
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(CLASSIC_PING_OK)
        .create();
    Ok(SubsonicClient::connect(server_url(server)?, credentials())?)
}

#[derive(Clone, Copy)]
enum Scope {
    Any,
    Audiobooks,
    AllFolders,
}

fn expect(server: &mut ServerGuard, path: &str, scope: Scope, body: &str) -> Mock {
    let query = match scope {
        Scope::Audiobooks => Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded(FOLDER_PARAM.into(), AUDIOBOOKS.into()),
        ]),
        Scope::Any | Scope::AllFolders => common_query_matchers(),
    };
    server
        .mock("GET", path)
        .match_query(query)
        .match_request(move |request| {
            let path_and_query = request.path_and_query();
            let unscoped = !path_and_query.contains(FOLDER_PARAM);
            token_is_valid(path_and_query) && (unscoped || !matches!(scope, Scope::AllFolders))
        })
        .with_body(body)
        .expect(1)
        .create()
}

fn browse_everything(client: &SubsonicClient) -> Result<(), Box<dyn std::error::Error>> {
    client.album_list(&AlbumListType::Newest, Page::new(PAGE_SIZE, 0)?)?;
    client.artists()?;
    client.search(
        &SearchQuery::try_from("blue")?,
        SearchPages {
            artists: Page::new(PAGE_SIZE, 0)?,
            albums: Page::new(PAGE_SIZE, 0)?,
            tracks: Page::new(PAGE_SIZE, 0)?,
        },
    )?;
    client.random_songs(&RandomSongFilter::default(), SongCount::new(SONG_COUNT)?)?;
    Ok(())
}

#[test]
fn lists_the_servers_music_folders() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let folders_mock = expect(&mut server, FOLDERS_PATH, Scope::Any, NAVIDROME_FOLDERS);

    let folders = client.music_folders()?;

    folders_mock.assert();
    assert_eq!(
        folders
            .iter()
            .map(|folder| folder.name.as_str())
            .collect::<Vec<_>>(),
        ["Music", "Audiobooks"]
    );
    Ok(())
}

#[test]
fn a_chosen_folder_scopes_albums_artists_search_and_random_songs()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mocks = [
        expect(
            &mut server,
            ALBUM_LIST_PATH,
            Scope::Audiobooks,
            NAVIDROME_ALBUM_LIST,
        ),
        expect(
            &mut server,
            ARTISTS_PATH,
            Scope::Audiobooks,
            NAVIDROME_ARTISTS,
        ),
        expect(
            &mut server,
            SEARCH_PATH,
            Scope::Audiobooks,
            NAVIDROME_SEARCH,
        ),
        expect(
            &mut server,
            RANDOM_SONGS_PATH,
            Scope::Audiobooks,
            NAVIDROME_RANDOM_SONGS,
        ),
    ];

    client.set_music_folder(Some(MusicFolderId::try_from(AUDIOBOOKS)?));
    browse_everything(&client)?;

    for mock in mocks {
        mock.assert();
    }
    Ok(())
}

#[test]
fn choosing_all_folders_stops_sending_a_folder() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let mocks = [
        expect(
            &mut server,
            ALBUM_LIST_PATH,
            Scope::AllFolders,
            NAVIDROME_ALBUM_LIST,
        ),
        expect(
            &mut server,
            ARTISTS_PATH,
            Scope::AllFolders,
            NAVIDROME_ARTISTS,
        ),
        expect(
            &mut server,
            SEARCH_PATH,
            Scope::AllFolders,
            NAVIDROME_SEARCH,
        ),
        expect(
            &mut server,
            RANDOM_SONGS_PATH,
            Scope::AllFolders,
            NAVIDROME_RANDOM_SONGS,
        ),
    ];

    client.set_music_folder(Some(MusicFolderId::try_from(AUDIOBOOKS)?));
    client.set_music_folder(None);
    browse_everything(&client)?;

    for mock in mocks {
        mock.assert();
    }
    Ok(())
}

#[test]
fn the_folder_index_follows_the_chosen_folder() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let indexes = expect(
        &mut server,
        INDEXES_PATH,
        Scope::Audiobooks,
        NAVIDROME_INDEXES,
    );

    client.set_music_folder(Some(MusicFolderId::try_from(AUDIOBOOKS)?));
    let root = client.folder_index()?;

    indexes.assert();
    assert_eq!(root.folders.len(), 2);
    Ok(())
}

#[test]
fn opens_a_directory_by_its_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let directory = server
        .mock("GET", DIRECTORY_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), JONI_DIRECTORY.into()),
        ]))
        .with_body(NAVIDROME_DIRECTORY)
        .expect(1)
        .create();

    let contents = client.music_directory(&DirectoryId::try_from(JONI_DIRECTORY)?)?;

    directory.assert();
    assert_eq!(contents.tracks.len(), 2);
    Ok(())
}
