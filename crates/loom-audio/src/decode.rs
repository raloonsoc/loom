mod codecs;
mod error;
mod source;

use std::{
    io::{self, Read},
    num::{NonZeroU16, NonZeroU32},
};

pub use codecs::Codecs;
pub use error::DecodeError;
use source::UnseekableSource;
use symphonia::core::{
    audio::Position,
    codecs::{
        CodecParameters,
        audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions},
    },
    errors::Error as SymphoniaError,
    formats::{FormatOptions, FormatReader, TrackType, probe::Hint},
    io::{MediaSourceStream, MediaSourceStreamOptions},
    meta::MetadataOptions,
};

use loom_domain::{BitDepth, DecodedFormat, Hertz};

use crate::{AudioFormat, ChannelCount, SampleRate, remix::source_layout};

pub struct Decoder {
    reader: Box<dyn FormatReader>,
    codec: Box<dyn AudioDecoder>,
    track_id: u32,
    format: AudioFormat,
    decoded: DecodedFormat,
    layout: Position,
    samples: Vec<f32>,
}

impl Decoder {
    /// # Errors
    ///
    /// Returns [`DecodeError`] when the source cannot be read, its container or
    /// codec is not supported, or it holds no audio track with a known sample
    /// rate and channel layout.
    #[tracing::instrument(skip_all)]
    pub fn open<R: Read + Send + 'static>(source: R, codecs: &Codecs) -> Result<Self, DecodeError> {
        let stream = MediaSourceStream::new(
            Box::new(UnseekableSource::new(source)),
            MediaSourceStreamOptions::default(),
        );
        let reader = symphonia::default::get_probe().probe(
            &Hint::new(),
            stream,
            FormatOptions::default(),
            MetadataOptions::default(),
        )?;
        let track = reader
            .default_track(TrackType::Audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        let track_id = track.id;
        let parameters = track
            .codec_params
            .as_ref()
            .and_then(CodecParameters::audio)
            .ok_or(DecodeError::NoAudioTrack)?;
        let format = track_format(parameters)?;
        let layout = parameters
            .channels
            .as_ref()
            .map_or_else(Position::empty, |channels| {
                source_layout(channels, usize::from(format.channels))
            });
        let decoded = DecodedFormat {
            codec: codecs::audio_codec(parameters.codec),
            sample_rate: parameters
                .sample_rate
                .and_then(|rate| Hertz::try_from(rate).ok()),
            bit_depth: parameters
                .bits_per_sample
                .and_then(|bits| u8::try_from(bits).ok())
                .and_then(|bits| BitDepth::try_from(bits).ok()),
            surround: None,
        };
        let codec = codecs
            .registry
            .make_audio_decoder(parameters, &AudioDecoderOptions::default())?;
        tracing::debug!(
            sample_rate = format.sample_rate.0.get(),
            channels = format.channels.0.get(),
            "audio decoder opened"
        );
        Ok(Self {
            reader,
            codec,
            track_id,
            format,
            decoded,
            layout,
            samples: Vec::new(),
        })
    }

    #[must_use]
    pub fn format(&self) -> AudioFormat {
        self.format
    }

    pub(crate) fn layout(&self) -> Position {
        self.layout
    }

    #[must_use]
    pub fn decoded_format(&self) -> DecodedFormat {
        self.decoded
    }

    /// # Errors
    ///
    /// Returns [`DecodeError`] when the source fails, the stream needs a reset,
    /// or a decoded packet does not match the track format. Malformed packets
    /// are skipped.
    pub fn next_block(&mut self) -> Result<Option<&[f32]>, DecodeError> {
        loop {
            let packet = match self.reader.next_packet() {
                Ok(Some(packet)) => packet,
                Ok(None) => return Ok(None),
                Err(SymphoniaError::IoError(error))
                    if error.kind() == io::ErrorKind::UnexpectedEof =>
                {
                    tracing::debug!("audio source ended inside a packet");
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            };
            if packet.track_id != self.track_id {
                continue;
            }
            match self.codec.decode(&packet) {
                Ok(block) => {
                    let spec = block.spec();
                    if spec.rate() != self.format.sample_rate.0.get()
                        || spec.channels().count() != usize::from(self.format.channels)
                    {
                        return Err(DecodeError::FormatChanged);
                    }
                    block.copy_to_vec_interleaved(&mut self.samples);
                    return Ok(Some(&self.samples));
                }
                Err(SymphoniaError::DecodeError(reason)) => {
                    tracing::warn!(reason, "skipping a malformed audio packet");
                }
                Err(error) => return Err(error.into()),
            }
        }
    }
}

fn track_format(parameters: &AudioCodecParameters) -> Result<AudioFormat, DecodeError> {
    let sample_rate = parameters
        .sample_rate
        .and_then(NonZeroU32::new)
        .map(SampleRate)
        .ok_or(DecodeError::MissingSampleRate)?;
    let channels = parameters
        .channels
        .as_ref()
        .and_then(|channels| u16::try_from(channels.count()).ok())
        .and_then(NonZeroU16::new)
        .map(ChannelCount)
        .ok_or(DecodeError::MissingChannels)?;
    Ok(AudioFormat {
        sample_rate,
        channels,
    })
}
