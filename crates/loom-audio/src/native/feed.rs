use std::{
    io::{Cursor, Read},
    sync::OnceLock,
};

use loom_domain::{AuthenticatedUrl, SpatialContainer, Surround};

use super::{
    probe::Probe,
    sniff::{self, SNIFF_LENGTH},
};
use crate::{BufferCapacity, ByteOffset, HttpStream, Seekability, StreamError};

const SUPPLY_SIZE: usize = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ByteSpan {
    pub(super) offset: u64,
    pub(super) length: Option<u64>,
}

pub(super) trait Reply {
    fn describe(&mut self, total_length: u64, container: SpatialContainer);

    fn supply(&mut self, bytes: &[u8]);

    fn is_cancelled(&self) -> bool;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Describe {
    Skip,
    Length,
}

pub(super) struct Feed<'a> {
    pub(super) url: &'a AuthenticatedUrl,
    pub(super) declared: SpatialContainer,
    pub(super) sniffed: &'a OnceLock<SpatialContainer>,
    pub(super) span: ByteSpan,
    pub(super) describe: Describe,
}

impl Feed<'_> {
    #[tracing::instrument(skip_all, fields(offset = self.span.offset))]
    pub(super) fn run(
        &self,
        reply: &mut impl Reply,
        mut found: impl FnMut(Surround),
    ) -> Result<(), StreamError> {
        let offset = self.span.offset;
        let mut stream = self.open(offset)?;
        let total = match stream.seekability() {
            Seekability::Bytes { length } => Some(length),
            Seekability::Unsupported => None,
        };
        let mut head = Vec::new();
        if self.describe == Describe::Length {
            let total = total.ok_or(StreamError::RangeIgnored)?;
            let container = if offset == 0 {
                head = read_head(&mut stream)?;
                sniff::container(&head)
            } else {
                sniff::container(&read_head(&mut self.open(0)?)?)
            };
            let container = *self
                .sniffed
                .get_or_init(|| container.unwrap_or(self.declared));
            reply.describe(total, container);
        }
        let mut body = Cursor::new(head).chain(stream);
        let available = total.map(|total| total.saturating_sub(offset));
        let mut remaining = self.span.length;
        let mut supplied = 0;
        let container = self.sniffed.get().copied().unwrap_or(self.declared);
        let mut probe = Probe::new(container, offset);
        let mut buffer = vec![0; SUPPLY_SIZE];
        while remaining != Some(0) {
            if reply.is_cancelled() {
                return Ok(());
            }
            let wanted = remaining
                .and_then(|remaining| usize::try_from(remaining).ok())
                .map_or(buffer.len(), |remaining| remaining.min(buffer.len()));
            let read = body.read(&mut buffer[..wanted])?;
            if read == 0 {
                break;
            }
            let chunk = &buffer[..read];
            if let Some(surround) = probe.observe(chunk) {
                found(surround);
            }
            reply.supply(chunk);
            let read = u64::try_from(read).unwrap_or(u64::MAX);
            supplied += read;
            remaining = remaining.map(|remaining| remaining.saturating_sub(read));
        }
        if let Some(surround) = probe.finish() {
            found(surround);
        }
        let expected = match (self.span.length, available) {
            (Some(length), Some(available)) => Some(length.min(available)),
            (None, available) => available,
            (Some(_), None) => None,
        };
        if expected.is_some_and(|expected| supplied < expected) {
            return Err(StreamError::Connection);
        }
        Ok(())
    }

    fn open(&self, offset: u64) -> Result<HttpStream, StreamError> {
        HttpStream::open(self.url, ByteOffset(offset), BufferCapacity::default())
    }
}

fn read_head(stream: &mut HttpStream) -> Result<Vec<u8>, StreamError> {
    let mut head = vec![0; SNIFF_LENGTH];
    let mut filled = 0;
    while filled < head.len() {
        let read = stream.read(&mut head[filled..])?;
        if read == 0 {
            break;
        }
        filled += read;
    }
    head.truncate(filled);
    Ok(head)
}

#[cfg(test)]
mod tests {
    use std::error::Error;

    use mockito::{Server, ServerGuard};

    use super::*;

    const BODY: &[u8] = b"0123456789";

    #[derive(Default)]
    struct Recorded {
        length: Option<u64>,
        container: Option<SpatialContainer>,
        bytes: Vec<u8>,
        cancelled: bool,
    }

    impl Reply for Recorded {
        fn describe(&mut self, total_length: u64, container: SpatialContainer) {
            self.length = Some(total_length);
            self.container = Some(container);
        }

        fn supply(&mut self, bytes: &[u8]) {
            self.bytes.extend_from_slice(bytes);
        }

        fn is_cancelled(&self) -> bool {
            self.cancelled
        }
    }

    fn feed(
        server: &ServerGuard,
        span: ByteSpan,
        describe: Describe,
        reply: &mut Recorded,
    ) -> Result<(), StreamError> {
        Feed {
            url: &AuthenticatedUrl::new(format!("{}/rest/stream", server.url())),
            declared: SpatialContainer::Flac,
            sniffed: &OnceLock::new(),
            span,
            describe,
        }
        .run(reply, |_| {})
    }

    fn ranged(server: &mut ServerGuard) -> mockito::Mock {
        server
            .mock("GET", "/rest/stream")
            .with_header("accept-ranges", "bytes")
            .with_body(BODY)
            .create()
    }

    #[test]
    fn describes_the_resource_and_supplies_only_the_requested_bytes() -> Result<(), Box<dyn Error>>
    {
        let mut server = Server::new();
        let _mock = ranged(&mut server);
        let mut reply = Recorded::default();

        feed(
            &server,
            ByteSpan {
                offset: 0,
                length: Some(2),
            },
            Describe::Length,
            &mut reply,
        )?;

        assert_eq!(reply.length, Some(10));
        assert_eq!(reply.bytes, b"01");
        Ok(())
    }

    #[test]
    fn the_bytes_name_the_container_even_when_the_file_claims_another() -> Result<(), Box<dyn Error>>
    {
        const MP4_HEAD: &[u8] = b"\0\0\0\x20ftypisom\0\0\x02\0";
        let mut server = Server::new();
        let _mock = server
            .mock("GET", "/rest/stream")
            .with_header("accept-ranges", "bytes")
            .with_header("content-type", "audio/eac3")
            .with_body(MP4_HEAD)
            .create();
        let sniffed = OnceLock::new();
        let mut reply = Recorded::default();

        Feed {
            url: &AuthenticatedUrl::new(format!("{}/rest/stream", server.url())),
            declared: SpatialContainer::Eac3,
            sniffed: &sniffed,
            span: ByteSpan {
                offset: 0,
                length: Some(2),
            },
            describe: Describe::Length,
        }
        .run(&mut reply, |_| {})?;

        assert_eq!(reply.container, Some(SpatialContainer::Mp4));
        assert_eq!(sniffed.get(), Some(&SpatialContainer::Mp4));
        assert_eq!(reply.bytes, &MP4_HEAD[..2]);
        Ok(())
    }

    #[test]
    fn supplies_from_an_offset_to_the_end() -> Result<(), Box<dyn Error>> {
        let mut server = Server::new();
        let mock = server
            .mock("GET", "/rest/stream")
            .match_header("range", "bytes=4-")
            .with_status(206)
            .with_header("content-range", "bytes 4-9/10")
            .with_body(&BODY[4..])
            .create();
        let mut reply = Recorded::default();

        feed(
            &server,
            ByteSpan {
                offset: 4,
                length: None,
            },
            Describe::Skip,
            &mut reply,
        )?;

        mock.assert();
        assert_eq!(reply.bytes, b"456789");
        assert_eq!(reply.length, None);
        Ok(())
    }

    #[test]
    fn refuses_to_describe_a_server_that_cannot_serve_ranges() {
        let mut server = Server::new();
        let _mock = server.mock("GET", "/rest/stream").with_body(BODY).create();
        let span = ByteSpan {
            offset: 0,
            length: Some(2),
        };

        assert_eq!(
            feed(&server, span, Describe::Length, &mut Recorded::default()),
            Err(StreamError::RangeIgnored)
        );
    }

    #[test]
    fn a_cancelled_request_stops_quietly() -> Result<(), Box<dyn Error>> {
        let mut server = Server::new();
        let _mock = ranged(&mut server);
        let mut reply = Recorded {
            cancelled: true,
            ..Recorded::default()
        };
        let span = ByteSpan {
            offset: 0,
            length: None,
        };

        feed(&server, span, Describe::Skip, &mut reply)?;

        assert_eq!(reply.bytes, Vec::<u8>::new());
        Ok(())
    }

    #[test]
    fn reports_a_server_error() {
        let mut server = Server::new();
        let _mock = server.mock("GET", "/rest/stream").with_status(500).create();
        let span = ByteSpan {
            offset: 0,
            length: None,
        };

        assert_eq!(
            feed(&server, span, Describe::Skip, &mut Recorded::default()),
            Err(StreamError::HttpStatus(500))
        );
    }
}
