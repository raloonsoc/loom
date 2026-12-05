use std::{
    io::Read,
    sync::Arc,
    thread::{self, JoinHandle},
    time::Duration,
};

use thiserror::Error;

use crate::{
    AudioFormat, AudioOutput, Codecs, Decoder, OutputError, Pipeline, PipelineError,
    output::{Delivery, SampleProducer, sample_ring},
};

const DECODER_THREAD_NAME: &str = "loom-audio-decode";
const RING_DURATION: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum PlaybackError {
    #[error(transparent)]
    Output(#[from] OutputError),
    #[error(transparent)]
    Pipeline(#[from] PipelineError),
    #[error("failed to start the audio decoder thread")]
    DecoderThread,
    #[error("audio decoder thread stopped unexpectedly")]
    DecoderStopped,
}

pub struct Playback {
    decoder: JoinHandle<Result<(), PipelineError>>,
}

impl Playback {
    /// # Errors
    ///
    /// Returns [`PlaybackError`] when the decoder thread cannot be spawned or
    /// the output cannot start.
    #[tracing::instrument(skip_all)]
    pub fn start<R, O>(
        source: R,
        codecs: Arc<Codecs>,
        output: &mut O,
    ) -> Result<Self, PlaybackError>
    where
        R: Read + Send + 'static,
        O: AudioOutput,
    {
        let format = output.format();
        let (producer, consumer) = sample_ring(format, RING_DURATION);
        let span = tracing::Span::current();
        let decoder = thread::Builder::new()
            .name(DECODER_THREAD_NAME.into())
            .spawn(move || {
                span.in_scope(|| {
                    decode_into(source, &codecs, format, producer).inspect_err(|error| {
                        tracing::error!(%error, "audio decoding failed");
                    })
                })
            })
            .map_err(|error| {
                tracing::error!(%error, "failed to spawn the audio decoder");
                PlaybackError::DecoderThread
            })?;
        output.start(consumer)?;
        Ok(Self { decoder })
    }

    /// # Errors
    ///
    /// Returns [`PlaybackError`] when decoding failed or the decoder thread
    /// panicked.
    pub fn join(self) -> Result<(), PlaybackError> {
        self.decoder
            .join()
            .map_err(|_| PlaybackError::DecoderStopped)?
            .map_err(PlaybackError::from)
    }
}

fn decode_into<R: Read + Send + 'static>(
    source: R,
    codecs: &Codecs,
    format: AudioFormat,
    mut producer: SampleProducer,
) -> Result<(), PipelineError> {
    let decoder = Decoder::open(source, codecs)?;
    let mut pipeline = Pipeline::new(decoder, format)?;
    while let Some(block) = pipeline.next_block()? {
        if producer.push_all(block) == Delivery::ConsumerGone {
            tracing::debug!("audio output dropped, stopping the decoder");
            return Ok(());
        }
    }
    tracing::debug!("audio decoder reached the end of the stream");
    Ok(())
}
