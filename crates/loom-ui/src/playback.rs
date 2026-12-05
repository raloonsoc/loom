use std::sync::Arc;
use std::sync::mpsc::Receiver;

use loom_audio::{Command, Engine, EngineError};
use loom_domain::PlaybackEvent;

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
}

impl PlaybackControl for Engine {
    fn send(&self, command: Command) -> Result<(), EngineError> {
        Engine::send(self, command)
    }
}
