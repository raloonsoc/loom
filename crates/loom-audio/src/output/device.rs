use std::{
    num::{NonZeroU16, NonZeroU32},
    sync::mpsc::{self, Receiver, SyncSender, TrySendError},
};

use cpal::{
    Device, FromSample, I24, OutputCallbackInfo, SampleFormat, SizedSample, Stream,
    SupportedStreamConfig, U24,
    traits::{DeviceTrait, HostTrait, StreamTrait},
};

use super::{AudioOutput, OutputError, SampleConsumer};
use crate::{AudioFormat, ChannelCount, SampleRate};

const STREAM_ERROR_CAPACITY: usize = 16;

pub struct DeviceOutput {
    device: Device,
    config: SupportedStreamConfig,
    format: AudioFormat,
    stream: Option<Stream>,
    error_sender: SyncSender<OutputError>,
    errors: Receiver<OutputError>,
}

impl DeviceOutput {
    /// # Errors
    ///
    /// Returns [`OutputError`] when the system has no default output device or
    /// the device does not report a usable output configuration.
    #[tracing::instrument(skip_all)]
    pub fn open_default() -> Result<Self, OutputError> {
        let device = cpal::default_host()
            .default_output_device()
            .ok_or(OutputError::NoDevice)?;
        let config = device
            .default_output_config()
            .map_err(|error| OutputError::Device(error.kind()))?;
        let format = AudioFormat {
            sample_rate: NonZeroU32::new(config.sample_rate())
                .map(SampleRate)
                .ok_or(OutputError::UnsupportedConfig)?,
            channels: NonZeroU16::new(config.channels())
                .map(ChannelCount)
                .ok_or(OutputError::UnsupportedConfig)?,
        };
        let (error_sender, errors) = mpsc::sync_channel(STREAM_ERROR_CAPACITY);
        tracing::info!(
            sample_rate = format.sample_rate.0.get(),
            channels = format.channels.0.get(),
            sample_format = %config.sample_format(),
            "audio output device opened"
        );
        Ok(Self {
            device,
            config,
            format,
            stream: None,
            error_sender,
            errors,
        })
    }

    pub fn stream_errors(&self) -> impl Iterator<Item = OutputError> + '_ {
        self.errors.try_iter()
    }

    fn build<T: SizedSample + FromSample<f32>>(
        &self,
        mut samples: SampleConsumer,
    ) -> Result<Stream, OutputError> {
        let error_sender = self.error_sender.clone();
        self.device
            .build_output_stream::<T, _, _>(
                self.config.config(),
                move |output: &mut [T], _: &OutputCallbackInfo| {
                    samples.fill(output);
                },
                move |error: cpal::Error| report(&error_sender, &error),
                None,
            )
            .map_err(|error| OutputError::Device(error.kind()))
    }
}

impl AudioOutput for DeviceOutput {
    fn format(&self) -> AudioFormat {
        self.format
    }

    #[tracing::instrument(skip_all)]
    fn start(&mut self, samples: SampleConsumer) -> Result<(), OutputError> {
        let stream = match self.config.sample_format() {
            SampleFormat::I8 => self.build::<i8>(samples),
            SampleFormat::I16 => self.build::<i16>(samples),
            SampleFormat::I24 => self.build::<I24>(samples),
            SampleFormat::I32 => self.build::<i32>(samples),
            SampleFormat::I64 => self.build::<i64>(samples),
            SampleFormat::U8 => self.build::<u8>(samples),
            SampleFormat::U16 => self.build::<u16>(samples),
            SampleFormat::U24 => self.build::<U24>(samples),
            SampleFormat::U32 => self.build::<u32>(samples),
            SampleFormat::U64 => self.build::<u64>(samples),
            SampleFormat::F32 => self.build::<f32>(samples),
            SampleFormat::F64 => self.build::<f64>(samples),
            _ => Err(OutputError::UnsupportedConfig),
        }?;
        stream
            .play()
            .map_err(|error| OutputError::Device(error.kind()))?;
        self.stream = Some(stream);
        Ok(())
    }

    fn stop(&mut self) {
        self.stream = None;
    }
}

fn report(sender: &SyncSender<OutputError>, error: &cpal::Error) {
    match sender.try_send(OutputError::Device(error.kind())) {
        Ok(()) | Err(TrySendError::Full(_) | TrySendError::Disconnected(_)) => {}
    }
}
