mod device;
mod mixer;
mod ring;
mod transport;

pub use device::{DeviceOutput, output_devices};
use loom_domain::OutputRoute;
pub use mixer::SampleConsumer;
pub(crate) use mixer::{Handover, Relay};
pub(crate) use ring::{Delivery, Lane, SampleProducer, sample_ring};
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

    /// # Errors
    ///
    /// Returns [`OutputError`] when the output cannot stop asking for samples
    /// while it stays open.
    fn suspend(&mut self) -> Result<(), OutputError>;

    /// # Errors
    ///
    /// Returns [`OutputError`] when a suspended output cannot ask for samples
    /// again.
    fn resume(&mut self) -> Result<(), OutputError>;

    fn route(&self) -> OutputRoute {
        OutputRoute::default()
    }
}
