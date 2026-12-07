use std::{
    io,
    sync::{Arc, mpsc::Sender},
    thread,
    time::Duration,
};

use loom_domain::{StreamQuality, Track, TrackFailure};

use super::{Generation, Message, OpenedTrack, Report, TrackSource};
use crate::{
    AudioFormat, Codecs, DecodeError, Decoder, Pipeline, PipelineError,
    output::{Delivery, SampleProducer},
};

const DECODER_THREAD_NAME: &str = "loom-audio-decode";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Seeking,
    Streaming,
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
            Err(failure) => self.report(Report::Failed(failure)),
        }
    }

    fn decode(&mut self) -> Result<(), TrackFailure> {
        let OpenedTrack { reader, starts_at } = self
            .source
            .open(&self.track, self.position, self.quality)
            .map_err(|error| {
                tracing::warn!(%error, "audio source could not open the track");
                TrackFailure::Unavailable
            })?;
        let decoder = Decoder::open(reader, &self.codecs).map_err(|error| failure(error.into()))?;
        let format = decoder.decoded_format();
        let mut pipeline = Pipeline::new(decoder, self.format).map_err(failure)?;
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
        while let Some(block) = pipeline.next_block().map_err(failure)? {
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

fn failure(error: PipelineError) -> TrackFailure {
    tracing::warn!(%error, "audio decoding failed");
    match error {
        PipelineError::Decode(DecodeError::Stream(_)) => TrackFailure::Unavailable,
        PipelineError::Decode(_) | PipelineError::Resample(_) => TrackFailure::Undecodable,
    }
}
