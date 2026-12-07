use std::sync::Arc;
use std::sync::mpsc::Receiver;

use loom_audio::{Command, Engine, EngineError, OutputError};
use loom_domain::{OutputDevice, PlaybackEvent};

pub struct Playback {
    pub control: Arc<dyn PlaybackControl>,
    pub events: Receiver<PlaybackEvent>,
}

pub trait PlaybackControl: Send + Sync {
    /// # Errors
    ///
    /// Returns [`EngineError::Stopped`] when the playback engine is no longer
    /// running.
    fn send(&self, command: Command) -> Result<(), EngineError>;

    /// # Errors
    ///
    /// Returns [`OutputError`] when the system cannot list its audio outputs.
    fn output_devices(&self) -> Result<Vec<OutputDevice>, OutputError>;
}

impl PlaybackControl for Engine {
    fn send(&self, command: Command) -> Result<(), EngineError> {
        Engine::send(self, command)
    }

    fn output_devices(&self) -> Result<Vec<OutputDevice>, OutputError> {
        loom_audio::output_devices()
    }
}
