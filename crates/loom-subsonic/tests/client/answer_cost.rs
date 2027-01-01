use std::io::{self, Write};
use std::time::{Duration, Instant};

use loom_subsonic::{AlbumListType, Page, SubsonicClient};
use serde_json::{Value, json};

use crate::support::{PING_PATH, common_query_matchers, credentials, server_url};

type Failure = Box<dyn std::error::Error>;

const ALBUM_LIST_PATH: &str = "/rest/getAlbumList2";
const PING_OK: &str = include_str!("../fixtures/subsonic_classic_ping_ok.json");
const ALBUM_LIST: &str = include_str!("../fixtures/navidrome_album_list2.json");
const ALBUMS_IN_THE_LIST: &str = "/subsonic-response/albumList2/album";
const ANSWER_SIZES: [u16; 2] = [1, 500];
const READS: usize = 51;
const MILLISECONDS: f64 = 1000.0;
const BYTES_IN_A_KILOBYTE: usize = 1000;

fn answer_with(albums: u16) -> Result<String, Failure> {
    let mut answer: Value = serde_json::from_str(ALBUM_LIST)?;
    let list = answer
        .pointer_mut(ALBUMS_IN_THE_LIST)
        .and_then(Value::as_array_mut)
        .ok_or("the example has no albums")?;
    let example = list.first().cloned().ok_or("the example is empty")?;
    *list = (0..albums)
        .map(|index| {
            let mut album = example.clone();
            album["id"] = json!(format!("al-{index}"));
            album["coverArt"] = json!(format!("al-{index}"));
            album
        })
        .collect();
    Ok(answer.to_string())
}

fn median_read(albums: u16, answer: &str) -> Result<Duration, Failure> {
    let mut server = mockito::Server::new();
    server
        .mock("GET", PING_PATH)
        .match_query(common_query_matchers())
        .with_body(PING_OK)
        .create();
    server
        .mock("GET", ALBUM_LIST_PATH)
        .match_query(common_query_matchers())
        .with_body(answer)
        .expect(READS)
        .create();
    let client = SubsonicClient::connect(server_url(&server)?, credentials())?;
    let mut reads = Vec::with_capacity(READS);
    for _ in 0..READS {
        let began = Instant::now();
        let list = client.album_list(&AlbumListType::AlphabeticalByName, Page::new(albums, 0)?)?;
        reads.push(began.elapsed());
        assert_eq!(list.len(), usize::from(albums));
    }
    reads.sort_unstable();
    Ok(reads[READS / 2])
}

#[test]
#[ignore = "its result depends on the computer, run it with `just wait-times`"]
fn print_how_long_an_answer_takes_to_read() -> Result<(), Failure> {
    let mut out = io::stderr().lock();
    writeln!(
        out,
        "\n| Albums in the answer | Size | Ask and read, in ms |"
    )?;
    writeln!(out, "|---|---|---|")?;
    for albums in ANSWER_SIZES {
        let answer = answer_with(albums)?;
        let read = median_read(albums, &answer)?;
        writeln!(
            out,
            "| {albums} | {} kB | {:.2} |",
            answer.len().div_ceil(BYTES_IN_A_KILOBYTE),
            read.as_secs_f64() * MILLISECONDS
        )?;
    }
    Ok(())
}
