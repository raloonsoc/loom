use std::{
    io,
    sync::{Arc, mpsc::Sender},
    thread,
    time::Duration,
};

use loom_domain::{StreamInterruption, StreamQuality, Track, TrackFailure};

use super::{Generation, Message, OpenedTrack, Rendition, Report, TrackSource};
use crate::{
    AudioFormat, Codecs, DecodeError, Decoder, Pipeline, PipelineError, StreamError,
    output::{Delivery, SampleProducer},
};

const DECODER_THREAD_NAME: &str = "loom-audio-decode";
const SERVER_ERROR_MIN: u16 = 500;
const SERVER_ERROR_MAX: u16 = 599;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Seeking,
    Streaming,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecodeFailure {
    Track(TrackFailure),
    Stream(StreamInterruption),
}

struct Discard {
    remaining: usize,
    discarded: usize,
}

impl Discard {
    fn new(samples: usize) -> Self {
        Self {
            remaining: samples,
            discarded: 0,
        }
    }

    fn apply<'a>(&mut self, block: &'a [f32]) -> &'a [f32] {
        let cut = self.remaining.min(block.len());
        self.remaining -= cut;
        self.discarded += cut;
        block.get(cut..).unwrap_or_default()
    }
}

pub(super) struct DecodeJob {
    pub(super) track: Track,
    pub(super) position: Duration,
    pub(super) quality: StreamQuality,
    pub(super) rendition: Rendition,
    pub(super) generation: Generation,
    pub(super) format: AudioFormat,
    pub(super) source: Arc<dyn TrackSource>,
    pub(super) codecs: Arc<Codecs>,
    pub(super) producer: SampleProducer,
    pub(super) reports: Sender<Message>,
}

impl DecodeJob {
    #[tracing::instrument(skip_all, fields(track = %self.track.id, generation = self.generation.0))]
    pub(super) fn spawn(self) -> io::Result<()> {
        let span = tracing::Span::current();
        thread::Builder::new()
            .name(DECODER_THREAD_NAME.into())
            .spawn(move || span.in_scope(|| self.run()))
            .map(drop)
    }

    fn run(mut self) {
        match self.decode() {
            Ok(()) => tracing::debug!("audio decoder stopped"),
            Err(DecodeFailure::Track(failure)) => self.report(Report::Failed(failure)),
            Err(DecodeFailure::Stream(reason)) => self.report(Report::Interrupted(reason)),
        }
    }

    fn decode(&mut self) -> Result<(), DecodeFailure> {
        let OpenedTrack { reader, starts_at } = self
            .source
            .open(&self.track, self.position, self.quality, self.rendition)
            .map_err(|error| {
                tracing::warn!(%error, "audio source could not open the track");
                stream_failure(error)
            })?;
        let decoder =
            Decoder::open(reader, &self.codecs).map_err(|error| pipeline_failure(error.into()))?;
        let format = decoder.decoded_format();
        let mut pipeline = Pipeline::new(decoder, self.format).map_err(pipeline_failure)?;
        let channels = usize::from(self.format.channels);
        let rate = self.format.sample_rate;
        let skipped_frames = rate.frames_in(self.position.saturating_sub(starts_at));
        let mut discard = Discard::new(
            usize::try_from(skipped_frames)
                .unwrap_or(usize::MAX)
                .saturating_mul(channels),
        );
        let ready = |discard: &Discard| Report::Ready {
            format,
            position: starts_at
                + rate.duration_of(u64::try_from(discard.discarded / channels).unwrap_or(u64::MAX)),
        };
        let mut phase = Phase::Seeking;
        while let Some(block) = pipeline.next_block().map_err(pipeline_failure)? {
            let audible = discard.apply(block);
            if self.producer.is_abandoned() {
                return Ok(());
            }
            if audible.is_empty() {
                continue;
            }
            if phase == Phase::Seeking {
                self.report(ready(&discard));
                phase = Phase::Streaming;
            }
            if self.producer.push_all(audible) == Delivery::ConsumerGone {
                return Ok(());
            }
        }
        if phase == Phase::Seeking {
            self.report(ready(&discard));
        }
        self.producer.mark_complete();
        tracing::debug!("audio decoder reached the end of the track");
        Ok(())
    }

    fn report(&self, report: Report) {
        let message = Message::Decoder {
            generation: self.generation,
            report,
        };
        if self.reports.send(message).is_err() {
            tracing::debug!("playback engine is gone, dropping the decoder report");
        }
    }
}

fn stream_failure(error: StreamError) -> DecodeFailure {
    match error {
        StreamError::Connection | StreamError::ReaderStopped => {
            DecodeFailure::Stream(StreamInterruption::ConnectionLost)
        }
        StreamError::Timeout => DecodeFailure::Stream(StreamInterruption::TimedOut),
        StreamError::Tls => DecodeFailure::Stream(StreamInterruption::ServerUnreachable),
        StreamError::HttpStatus(status)
            if (SERVER_ERROR_MIN..=SERVER_ERROR_MAX).contains(&status) =>
        {
            DecodeFailure::Stream(StreamInterruption::ServerUnreachable)
        }
        StreamError::HttpStatus(_)
        | StreamError::Protocol
        | StreamError::Request
        | StreamError::RangeIgnored
        | StreamError::UnexpectedContentRange
        | StreamError::ReaderThread
        | StreamError::EmptyPlaylist => DecodeFailure::Track(TrackFailure::Unavailable),
    }
}

fn pipeline_failure(error: PipelineError) -> DecodeFailure {
    tracing::warn!(%error, "audio decoding failed");
    match error {
        PipelineError::Decode(DecodeError::Stream(stream)) => stream_failure(stream),
        PipelineError::Decode(DecodeError::Io(kind)) => io_failure(kind),
        PipelineError::Decode(_) | PipelineError::Resample(_) => {
            DecodeFailure::Track(TrackFailure::Undecodable)
        }
    }
}

fn io_failure(kind: io::ErrorKind) -> DecodeFailure {
    match kind {
        io::ErrorKind::TimedOut => DecodeFailure::Stream(StreamInterruption::TimedOut),
        io::ErrorKind::ConnectionReset
        | io::ErrorKind::ConnectionAborted
        | io::ErrorKind::ConnectionRefused
        | io::ErrorKind::BrokenPipe
        | io::ErrorKind::NetworkDown
        | io::ErrorKind::NetworkUnreachable
        | io::ErrorKind::HostUnreachable
        | io::ErrorKind::NotConnected => DecodeFailure::Stream(StreamInterruption::ConnectionLost),
        _ => DecodeFailure::Track(TrackFailure::Undecodable),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use loom_domain::{StreamInterruption, TrackFailure};

    use super::{DecodeFailure, pipeline_failure, stream_failure};
    use crate::{DecodeError, PipelineError, StreamError};

    #[test]
    fn classifies_network_stream_errors_as_stream_interruptions() {
        assert_eq!(
            stream_failure(StreamError::Connection),
            DecodeFailure::Stream(StreamInterruption::ConnectionLost)
        );
        assert_eq!(
            stream_failure(StreamError::Timeout),
            DecodeFailure::Stream(StreamInterruption::TimedOut)
        );
        assert_eq!(
            stream_failure(StreamError::HttpStatus(503)),
            DecodeFailure::Stream(StreamInterruption::ServerUnreachable)
        );
        assert_eq!(
            stream_failure(StreamError::Tls),
            DecodeFailure::Stream(StreamInterruption::ServerUnreachable)
        );
    }

    #[test]
    fn keeps_client_status_and_codec_errors_as_track_failures() {
        assert_eq!(
            stream_failure(StreamError::HttpStatus(404)),
            DecodeFailure::Track(TrackFailure::Unavailable)
        );
        assert_eq!(
            pipeline_failure(PipelineError::Decode(DecodeError::Malformed("bad frame"))),
            DecodeFailure::Track(TrackFailure::Undecodable)
        );
    }

    #[test]
    fn maps_network_io_errors_during_decode_to_stream_interruptions() {
        assert_eq!(
            pipeline_failure(PipelineError::Decode(DecodeError::Io(
                io::ErrorKind::TimedOut
            ))),
            DecodeFailure::Stream(StreamInterruption::TimedOut)
        );
        assert_eq!(
            pipeline_failure(PipelineError::Decode(DecodeError::Io(
                io::ErrorKind::ConnectionReset
            ))),
            DecodeFailure::Stream(StreamInterruption::ConnectionLost)
        );
    }
}
