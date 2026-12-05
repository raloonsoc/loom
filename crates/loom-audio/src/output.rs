mod device;
mod ring;

pub use device::DeviceOutput;
pub use ring::SampleConsumer;
pub(crate) use ring::{Delivery, SampleProducer, sample_ring};
use thiserror::Error;

use crate::AudioFormat;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum OutputError {
    #[error("no default audio output device")]
    NoDevice,
    #[error("audio output device has an unsupported configuration")]
    UnsupportedConfig,
    #[error("audio output device failed: {0:?}")]
    Device(cpal::ErrorKind),
}

pub trait AudioOutput {
    fn format(&self) -> AudioFormat;

    /// # Errors
    ///
    /// Returns [`OutputError`] when the output cannot start consuming samples.
    fn start(&mut self, samples: SampleConsumer) -> Result<(), OutputError>;
}
