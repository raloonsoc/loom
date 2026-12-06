use loom_domain::{PlaylistId, PlaylistVisibility, TrackId};
use loom_subsonic::PlaylistChanges;
use mockito::{Matcher, Mock, ServerGuard};

use crate::playlists::connected;
use crate::support::{common_query_matchers, token_is_valid};

const CREATE_PATH: &str = "/rest/createPlaylist";
const UPDATE_PATH: &str = "/rest/updatePlaylist";
const DELETE_PATH: &str = "/rest/deletePlaylist";
const PLAYLIST: &str = "pl-night-drive";
const CLASSIC_PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const NAVIDROME_PLAYLIST: &str =
    include_str!("../fixtures/navidrome_get_playlist_with_repeat.json");

fn values<'a>(path_and_query: &'a str, key: &str) -> Vec<&'a str> {
    path_and_query
        .split_once('?')
        .map_or("", |(_, query)| query)
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .filter(|(name, _)| *name == key)
        .map(|(_, value)| value)
        .collect()
}

fn expect_values(
    server: &mut ServerGuard,
    path: &str,
    expected: Vec<(&'static str, Vec<&'static str>)>,
    body: &str,
) -> Mock {
    server
        .mock("GET", path)
        .match_query(common_query_matchers())
        .match_request(move |request| {
            let path_and_query = request.path_and_query();
            token_is_valid(path_and_query)
                && expected
                    .iter()
                    .all(|(key, wanted)| values(path_and_query, key) == *wanted)
        })
        .with_body(body)
        .expect(1)
        .create()
}

fn tracks(ids: &[&str]) -> Result<Vec<TrackId>, loom_domain::IdError> {
    ids.iter().map(|id| TrackId::try_from(*id)).collect()
}

#[test]
fn removing_indexes_two_and_five_sends_them_from_the_highest_down()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let update = expect_values(
        &mut server,
        UPDATE_PATH,
        vec![
            ("playlistId", vec![PLAYLIST]),
            ("songIndexToRemove", vec!["5", "2"]),
        ],
        CLASSIC_PING_OK,
    );

    client.update_playlist(
        &PlaylistId::try_from(PLAYLIST)?,
        &PlaylistChanges {
            removed: vec![2, 5, 2],
            ..PlaylistChanges::default()
        },
    )?;

    update.assert();
    Ok(())
}

#[test]
fn updating_sends_name_comment_visibility_and_added_tracks_in_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let update = expect_values(
        &mut server,
        UPDATE_PATH,
        vec![
            ("name", vec!["Late%20drive"]),
            ("comment", vec!["Slow"]),
            ("public", vec!["false"]),
            ("songIdToAdd", vec!["tr-b", "tr-a", "tr-b"]),
            ("songIndexToRemove", vec![]),
        ],
        CLASSIC_PING_OK,
    );

    client.update_playlist(
        &PlaylistId::try_from(PLAYLIST)?,
        &PlaylistChanges {
            name: Some("Late drive".to_owned()),
            comment: Some("Slow".to_owned()),
            visibility: Some(PlaylistVisibility::Private),
            added: tracks(&["tr-b", "tr-a", "tr-b"])?,
            removed: Vec::new(),
        },
    )?;

    update.assert();
    Ok(())
}

#[test]
fn creating_a_playlist_sends_its_name_and_tracks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let create = expect_values(
        &mut server,
        CREATE_PATH,
        vec![
            ("name", vec!["Night%20drive"]),
            ("playlistId", vec![]),
            ("songId", vec!["tr-a", "tr-b"]),
        ],
        NAVIDROME_PLAYLIST,
    );

    let created = client.create_playlist("Night drive", &tracks(&["tr-a", "tr-b"])?)?;

    create.assert();
    assert_eq!(
        created.map(|detail| detail.playlist.id),
        Some(PlaylistId::try_from(PLAYLIST)?)
    );
    Ok(())
}

#[test]
fn creating_against_an_older_server_without_a_playlist_body_returns_none()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let create = expect_values(&mut server, CREATE_PATH, vec![], CLASSIC_PING_OK);

    let created = client.create_playlist("Night drive", &[])?;

    create.assert();
    assert_eq!(created, None);
    Ok(())
}

#[test]
fn replacing_tracks_resends_the_whole_list_in_the_new_order()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let replace = expect_values(
        &mut server,
        CREATE_PATH,
        vec![
            ("playlistId", vec![PLAYLIST]),
            ("name", vec![]),
            ("songId", vec!["tr-c", "tr-a", "tr-b"]),
        ],
        NAVIDROME_PLAYLIST,
    );

    client.replace_playlist_tracks(
        &PlaylistId::try_from(PLAYLIST)?,
        &tracks(&["tr-c", "tr-a", "tr-b"])?,
    )?;

    replace.assert();
    Ok(())
}

#[test]
fn deleting_a_playlist_sends_its_id() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = mockito::Server::new();
    let client = connected(&mut server)?;
    let delete = server
        .mock("GET", DELETE_PATH)
        .match_query(Matcher::AllOf(vec![
            common_query_matchers(),
            Matcher::UrlEncoded("id".into(), PLAYLIST.into()),
        ]))
        .with_body(CLASSIC_PING_OK)
        .expect(1)
        .create();

    client.delete_playlist(&PlaylistId::try_from(PLAYLIST)?)?;

    delete.assert();
    Ok(())
}
