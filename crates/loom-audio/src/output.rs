mod device;
mod ring;
mod transport;

pub use device::{DeviceOutput, output_devices};
use loom_domain::OutputRoute;
pub use ring::SampleConsumer;
pub(crate) use ring::{Delivery, SampleProducer, sample_ring};
use thiserror::Error;
pub(crate) use transport::{Gate, Transport};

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

    fn stop(&mut self);

    fn route(&self) -> OutputRoute {
        OutputRoute::default()
    }
}
