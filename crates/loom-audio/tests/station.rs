use std::error::Error;
use std::io::{self, Read};

use loom_audio::{BufferCapacity, HttpStream, Seekability, StreamError};
use loom_domain::StationUrl;
use mockito::ServerGuard;

type TestResult = Result<(), Box<dyn Error>>;

const PLS_PATH: &str = "/jazz.pls";
const LISTEN_PATH: &str = "/listen";
const LIVE_PATH: &str = "/live.mp3";
const PLS_CONTENT_TYPE: &str = "audio/x-scpls";
const MPEG_CONTENT_TYPE: &str = "audio/mpeg";
const CONTENT_TYPE: &str = "content-type";
const LIVE_BYTES: &[u8] = b"ID3 live radio frames";
const EMPTY_PLS: &str = "[playlist]\nNumberOfEntries=0\n";

fn station(server: &ServerGuard, path: &str) -> Result<StationUrl, Box<dyn Error>> {
    Ok(StationUrl::try_from(format!("{}{path}", server.url()))?)
}

fn pls_pointing_to(server: &ServerGuard) -> String {
    format!(
        "[playlist]\nNumberOfEntries=1\nFile1={}{LIVE_PATH}\nTitle1=Jazz\n",
        server.url()
    )
}

fn serve_live(server: &mut ServerGuard) -> mockito::Mock {
    server
        .mock("GET", LIVE_PATH)
        .with_header(CONTENT_TYPE, MPEG_CONTENT_TYPE)
        .with_chunked_body(|writer| writer.write_all(LIVE_BYTES))
        .expect(1)
        .create()
}

fn read_all(mut stream: HttpStream) -> io::Result<Vec<u8>> {
    let mut received = Vec::new();
    stream.read_to_end(&mut received)?;
    Ok(received)
}

#[test]
fn resolves_a_pls_station_to_its_first_stream() -> TestResult {
    let mut server = mockito::Server::new();
    let playlist = server
        .mock("GET", PLS_PATH)
        .with_body(pls_pointing_to(&server))
        .expect(1)
        .create();
    let live = serve_live(&mut server);

    let stream = HttpStream::open_station(&station(&server, PLS_PATH)?, BufferCapacity::default())?;

    assert_eq!(stream.seekability(), Seekability::Unsupported);
    assert_eq!(read_all(stream)?, LIVE_BYTES);
    playlist.assert();
    live.assert();
    Ok(())
}

#[test]
fn resolves_a_playlist_recognized_by_its_content_type() -> TestResult {
    let mut server = mockito::Server::new();
    let playlist = server
        .mock("GET", LISTEN_PATH)
        .with_header(CONTENT_TYPE, PLS_CONTENT_TYPE)
        .with_body(pls_pointing_to(&server))
        .expect(1)
        .create();
    let live = serve_live(&mut server);

    let stream =
        HttpStream::open_station(&station(&server, LISTEN_PATH)?, BufferCapacity::default())?;

    assert_eq!(read_all(stream)?, LIVE_BYTES);
    playlist.assert();
    live.assert();
    Ok(())
}

#[test]
fn plays_a_direct_station_stream_without_a_length() -> TestResult {
    let mut server = mockito::Server::new();
    let live = serve_live(&mut server);

    let stream =
        HttpStream::open_station(&station(&server, LIVE_PATH)?, BufferCapacity::default())?;

    assert_eq!(stream.seekability(), Seekability::Unsupported);
    assert_eq!(read_all(stream)?, LIVE_BYTES);
    live.assert();
    Ok(())
}

#[test]
fn rejects_a_playlist_without_streams() -> TestResult {
    let mut server = mockito::Server::new();
    server.mock("GET", PLS_PATH).with_body(EMPTY_PLS).create();

    let opened = HttpStream::open_station(&station(&server, PLS_PATH)?, BufferCapacity::default());

    assert_eq!(opened.err(), Some(StreamError::EmptyPlaylist));
    Ok(())
}
