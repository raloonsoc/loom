mod capacity;
mod error;
mod pump;
mod range;
mod station;

use std::{
    io::{self, Read},
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
        mpsc::{self, Receiver},
    },
    thread,
    time::Duration,
};

pub use capacity::BufferCapacity;
pub use error::StreamError;
use loom_domain::{AuthenticatedUrl, StationUrl};
use pump::{Message, Pump};
pub use range::{ByteOffset, Seekability};
use ureq::{
    Agent,
    http::{Response, header::RANGE},
};

const READER_THREAD_NAME: &str = "loom-audio-stream";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(15);
const READ_STALL_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReadState {
    Streaming,
    Finished,
    Failed(StreamError),
}

pub struct HttpStream {
    receiver: Receiver<Message>,
    chunk: Vec<u8>,
    position: usize,
    state: ReadState,
    seekability: Seekability,
    buffered: Arc<AtomicUsize>,
}

impl HttpStream {
    /// # Errors
    ///
    /// Returns [`StreamError`] when the request fails, the server answers with
    /// an error status, the server ignores or misreports a byte range requested
    /// through a non-zero `offset`, or the reader thread cannot be started.
    #[tracing::instrument(skip_all, fields(offset = offset.0))]
    pub fn open(
        url: &AuthenticatedUrl,
        offset: ByteOffset,
        capacity: BufferCapacity,
    ) -> Result<Self, StreamError> {
        Self::from_response(request(url, offset)?, offset, capacity)
    }

    /// # Errors
    ///
    /// Returns [`StreamError`] when the station or the stream its playlist
    /// points to cannot be reached, when the playlist names no playable
    /// stream, or when the reader thread cannot be started.
    #[tracing::instrument(skip_all)]
    pub fn open_station(url: &StationUrl, capacity: BufferCapacity) -> Result<Self, StreamError> {
        let response = request(&AuthenticatedUrl::new(url.as_str()), ByteOffset::START)?;
        let Some(playlist) = station::playlist_kind(url, response.headers()) else {
            return Self::from_response(response, ByteOffset::START, capacity);
        };
        let stream = station::first_stream(response, playlist)?;
        tracing::debug!("station playlist resolved");
        Self::open(
            &AuthenticatedUrl::new(stream.as_str()),
            ByteOffset::START,
            capacity,
        )
    }

    fn from_response(
        response: Response<ureq::Body>,
        offset: ByteOffset,
        capacity: BufferCapacity,
    ) -> Result<Self, StreamError> {
        let seekability = range::negotiate(response.status(), response.headers(), offset)?;
        let buffered = Arc::new(AtomicUsize::new(0));
        let (sender, receiver) = mpsc::sync_channel(capacity.chunk_count.get());
        let pump = Pump {
            body: response.into_body().into_reader(),
            sender,
            chunk_size: capacity.chunk_size,
            buffered: Arc::clone(&buffered),
        };
        let span = tracing::Span::current();
        thread::Builder::new()
            .name(READER_THREAD_NAME.into())
            .spawn(move || span.in_scope(|| pump.run()))
            .map_err(|error| {
                tracing::error!(%error, "failed to spawn the audio stream reader");
                StreamError::ReaderThread
            })?;
        tracing::debug!(?seekability, "audio stream opened");
        Ok(Self {
            receiver,
            chunk: Vec::new(),
            position: 0,
            state: ReadState::Streaming,
            seekability,
            buffered,
        })
    }

    #[must_use]
    pub fn seekability(&self) -> Seekability {
        self.seekability
    }

    #[must_use]
    pub fn buffered_bytes(&self) -> usize {
        self.buffered.load(Ordering::Relaxed)
    }

    fn receive(&mut self) {
        match self.receiver.recv() {
            Ok(Message::Chunk(chunk)) => {
                self.chunk = chunk;
                self.position = 0;
            }
            Ok(Message::End) => self.state = ReadState::Finished,
            Ok(Message::Failed(error)) => self.state = ReadState::Failed(error),
            Err(_) => self.state = ReadState::Failed(StreamError::ReaderStopped),
        }
    }

    fn copy_into(&mut self, buffer: &mut [u8]) -> usize {
        let remaining = &self.chunk[self.position..];
        let length = remaining.len().min(buffer.len());
        buffer[..length].copy_from_slice(&remaining[..length]);
        self.position += length;
        if self.position == self.chunk.len() {
            self.buffered.fetch_sub(self.chunk.len(), Ordering::Relaxed);
            self.chunk = Vec::new();
            self.position = 0;
        }
        length
    }
}

impl Read for HttpStream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if buffer.is_empty() {
            return Ok(0);
        }
        loop {
            if self.position < self.chunk.len() {
                return Ok(self.copy_into(buffer));
            }
            match self.state {
                ReadState::Streaming => self.receive(),
                ReadState::Finished => return Ok(0),
                ReadState::Failed(error) => return Err(error.into()),
            }
        }
    }
}

fn request(
    url: &AuthenticatedUrl,
    offset: ByteOffset,
) -> Result<Response<ureq::Body>, StreamError> {
    let agent: Agent = Agent::config_builder()
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_recv_response(Some(RESPONSE_TIMEOUT))
        .timeout_per_read(Some(READ_STALL_TIMEOUT))
        .build()
        .into();
    let request = agent.get(url.expose());
    let request = match offset.range_header() {
        Some(range) => request.header(RANGE, range),
        None => request,
    };
    request.call().map_err(StreamError::from)
}
