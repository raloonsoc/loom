use std::{
    error::Error,
    io::{self, Read, Write},
    num::NonZeroUsize,
    sync::{Mutex, PoisonError, mpsc},
    thread,
    time::{Duration, Instant},
};

use loom_audio::{BufferCapacity, ByteOffset, HttpStream, Seekability, StreamError};
use loom_domain::AuthenticatedUrl;
use mockito::{Matcher, ServerGuard};

type TestResult = Result<(), Box<dyn Error>>;

const STREAM_PATH: &str = "/rest/stream";
const TRACK_ID: &str = "track-42";
const TOKEN: &str = "fedcba9876543210fedcba9876543210";
const TEST_CHUNK_SIZE: NonZeroUsize = NonZeroUsize::new(1024).unwrap();
const TEST_CHUNK_COUNT: NonZeroUsize = NonZeroUsize::new(4).unwrap();
const SERVER_WRITE_SIZE: usize = 4 * 1024;
const BODY_PART_SIZE: usize = 64 * 1024;
const SMALL_BODY_SIZE: usize = 10 * 1024;
const ENDLESS_BODY_SIZE: usize = 64 * 1024 * 1024;
const PATTERN_LAST_BYTE: u8 = 250;
const SIGNAL_TIMEOUT: Duration = Duration::from_secs(10);
const FILL_DEADLINE: Duration = Duration::from_secs(5);
const SETTLE_DURATION: Duration = Duration::from_millis(250);
const POLL_INTERVAL: Duration = Duration::from_millis(5);
const RANGE_OFFSET: u64 = 100;
const PEEK_SIZE: usize = 16;

fn capacity() -> BufferCapacity {
    BufferCapacity {
        chunk_size: TEST_CHUNK_SIZE,
        chunk_count: TEST_CHUNK_COUNT,
    }
}

fn queued_bytes() -> usize {
    TEST_CHUNK_SIZE.get() * TEST_CHUNK_COUNT.get()
}

fn patterned_bytes(length: usize, seed: usize) -> Vec<u8> {
    (0..=PATTERN_LAST_BYTE)
        .cycle()
        .skip(seed)
        .take(length)
        .collect()
}

fn stream_url(server: &ServerGuard) -> AuthenticatedUrl {
    AuthenticatedUrl::new(format!("{}{STREAM_PATH}", server.url()))
        .with_parameter("id", TRACK_ID)
        .with_secret("t", TOKEN)
}

fn open_from_start(server: &ServerGuard) -> Result<HttpStream, StreamError> {
    HttpStream::open(&stream_url(server), ByteOffset::START, capacity())
}

fn write_in_pieces(writer: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
    bytes
        .chunks(SERVER_WRITE_SIZE)
        .try_for_each(|piece| writer.write_all(piece))
}

fn stream_error(error: &io::Error) -> Option<StreamError> {
    error
        .get_ref()
        .and_then(|inner| inner.downcast_ref::<StreamError>())
        .copied()
}

fn sample_buffered_bytes_until_full(stream: &HttpStream) -> Vec<usize> {
    let mut samples = Vec::new();
    let deadline = Instant::now() + FILL_DEADLINE;
    while Instant::now() < deadline {
        let buffered = stream.buffered_bytes();
        samples.push(buffered);
        if buffered >= queued_bytes() {
            break;
        }
        thread::sleep(POLL_INTERVAL);
    }
    let settled = Instant::now() + SETTLE_DURATION;
    while Instant::now() < settled {
        samples.push(stream.buffered_bytes());
        thread::sleep(POLL_INTERVAL);
    }
    samples
}

#[test]
fn keeps_memory_bounded_while_the_server_stalls_and_resumes_when_it_continues() -> TestResult {
    let mut server = mockito::Server::new();
    let first_part = patterned_bytes(BODY_PART_SIZE, 0);
    let second_part = patterned_bytes(BODY_PART_SIZE, 7);
    let (resume_sender, resume_receiver) = mpsc::channel::<()>();
    let resume_receiver = Mutex::new(resume_receiver);
    let served_first = first_part.clone();
    let served_second = second_part.clone();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_chunked_body(move |writer| {
            write_in_pieces(writer, &served_first)?;
            resume_receiver
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .recv_timeout(SIGNAL_TIMEOUT)
                .map_err(io::Error::other)?;
            write_in_pieces(writer, &served_second)
        })
        .create();

    let mut stream = open_from_start(&server)?;

    let limit = capacity().max_buffered_bytes();
    let peak = sample_buffered_bytes_until_full(&stream)
        .into_iter()
        .max()
        .unwrap_or_default();
    assert!(
        peak >= queued_bytes(),
        "the reader never filled the buffer: peak {peak}"
    );
    assert!(
        peak <= limit,
        "buffered {peak} bytes, above the {limit} byte limit"
    );

    let mut received_first = vec![0; BODY_PART_SIZE];
    stream.read_exact(&mut received_first)?;
    assert_eq!(received_first, first_part);

    resume_sender.send(())?;
    let mut received_second = Vec::new();
    stream.read_to_end(&mut received_second)?;
    assert_eq!(received_second, second_part);
    Ok(())
}

#[test]
fn reads_a_complete_body_then_reports_end_of_stream() -> TestResult {
    let mut server = mockito::Server::new();
    let body = patterned_bytes(SMALL_BODY_SIZE, 3);
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_body(&body)
        .create();

    let mut stream = open_from_start(&server)?;
    let mut received = Vec::new();
    stream.read_to_end(&mut received)?;

    assert_eq!(received, body);
    assert_eq!(stream.read(&mut [0; PEEK_SIZE])?, 0);
    assert_eq!(stream.buffered_bytes(), 0);
    Ok(())
}

#[test]
fn sends_the_authenticated_url_to_the_server() -> TestResult {
    let mut server = mockito::Server::new();
    let mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::AllOf(vec![
            Matcher::UrlEncoded("id".into(), TRACK_ID.into()),
            Matcher::UrlEncoded("t".into(), TOKEN.into()),
        ]))
        .with_body("audio")
        .create();

    let mut stream = open_from_start(&server)?;
    let mut received = Vec::new();
    stream.read_to_end(&mut received)?;

    mock.assert();
    assert_eq!(received, b"audio");
    Ok(())
}

#[test]
fn fails_to_open_when_the_server_answers_with_an_error_status() {
    let mut server = mockito::Server::new();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_status(404)
        .create();

    let result = open_from_start(&server);

    assert_eq!(result.err(), Some(StreamError::HttpStatus(404)));
}

#[test]
fn surfaces_a_connection_dropped_mid_body_as_a_read_error() -> TestResult {
    let mut server = mockito::Server::new();
    let body = patterned_bytes(SMALL_BODY_SIZE, 5);
    let truncated_body = body.clone();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_chunked_body(move |writer| {
            write_in_pieces(writer, &truncated_body)?;
            Err(io::Error::other("server crashed"))
        })
        .create();

    let mut stream = open_from_start(&server)?;
    let mut received = Vec::new();
    let Err(error) = stream.read_to_end(&mut received) else {
        return Err("a truncated stream ended cleanly".into());
    };

    assert!(stream_error(&error).is_some(), "unexpected error {error:?}");
    assert!(body.starts_with(&received));
    let Err(repeated) = stream.read(&mut [0; PEEK_SIZE]) else {
        return Err("a failed stream recovered into a clean read".into());
    };
    assert_eq!(stream_error(&repeated), stream_error(&error));
    Ok(())
}

#[test]
fn reports_byte_seekability_when_the_server_advertises_ranges() -> TestResult {
    let mut server = mockito::Server::new();
    let body = patterned_bytes(SMALL_BODY_SIZE, 1);
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_header("accept-ranges", "bytes")
        .with_body(&body)
        .create();

    let stream = open_from_start(&server)?;

    assert_eq!(
        stream.seekability(),
        Seekability::Bytes {
            length: u64::try_from(SMALL_BODY_SIZE)?
        }
    );
    Ok(())
}

#[test]
fn reports_no_seekability_for_a_chunked_transcoded_stream() -> TestResult {
    let mut server = mockito::Server::new();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_header("accept-ranges", "bytes")
        .with_chunked_body(|writer| writer.write_all(b"transcoded"))
        .create();

    let stream = open_from_start(&server)?;

    assert_eq!(stream.seekability(), Seekability::Unsupported);
    Ok(())
}

#[test]
fn opens_at_a_byte_offset_when_the_server_honours_the_range() -> TestResult {
    let mut server = mockito::Server::new();
    let body = patterned_bytes(SMALL_BODY_SIZE, 9);
    let tail = &body[usize::try_from(RANGE_OFFSET)?..];
    let last = SMALL_BODY_SIZE - 1;
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .match_header("range", format!("bytes={RANGE_OFFSET}-").as_str())
        .with_status(206)
        .with_header(
            "content-range",
            &format!("bytes {RANGE_OFFSET}-{last}/{SMALL_BODY_SIZE}"),
        )
        .with_body(tail)
        .create();

    let mut stream = HttpStream::open(&stream_url(&server), ByteOffset(RANGE_OFFSET), capacity())?;
    let mut received = Vec::new();
    stream.read_to_end(&mut received)?;

    assert_eq!(received, tail);
    assert_eq!(
        stream.seekability(),
        Seekability::Bytes {
            length: u64::try_from(SMALL_BODY_SIZE)?
        }
    );
    Ok(())
}

#[test]
fn rejects_a_byte_offset_when_the_server_ignores_the_range() {
    let mut server = mockito::Server::new();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_chunked_body(|writer| writer.write_all(b"whole transcoded stream"))
        .create();

    let result = HttpStream::open(&stream_url(&server), ByteOffset(RANGE_OFFSET), capacity());

    assert_eq!(result.err(), Some(StreamError::RangeIgnored));
}

#[test]
fn rejects_a_partial_response_that_starts_at_another_offset() {
    let mut server = mockito::Server::new();
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_status(206)
        .with_header("content-range", "bytes 0-9/10")
        .with_body("0123456789")
        .create();

    let result = HttpStream::open(&stream_url(&server), ByteOffset(RANGE_OFFSET), capacity());

    assert_eq!(result.err(), Some(StreamError::UnexpectedContentRange));
}

#[test]
fn dropping_the_stream_stops_the_reader_thread() -> TestResult {
    let mut server = mockito::Server::new();
    let (outcome_sender, outcome_receiver) = mpsc::channel::<Option<io::ErrorKind>>();
    let outcome_sender = Mutex::new(outcome_sender);
    let piece = patterned_bytes(SERVER_WRITE_SIZE, 0);
    let _mock = server
        .mock("GET", STREAM_PATH)
        .match_query(Matcher::Any)
        .with_chunked_body(move |writer| {
            let outcome = (0..ENDLESS_BODY_SIZE / SERVER_WRITE_SIZE)
                .try_for_each(|_| writer.write_all(&piece));
            outcome_sender
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .send(outcome.as_ref().err().map(io::Error::kind))
                .map_err(io::Error::other)?;
            outcome
        })
        .create();

    let mut stream = open_from_start(&server)?;
    stream.read_exact(&mut [0; PEEK_SIZE])?;
    drop(stream);

    let failed_write = outcome_receiver.recv_timeout(SIGNAL_TIMEOUT)?;
    assert!(
        failed_write.is_some(),
        "the server delivered the whole endless body, so nothing stopped reading"
    );
    Ok(())
}
