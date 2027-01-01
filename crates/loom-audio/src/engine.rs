mod decoder;
mod events;
mod recovery;
mod source;
mod state;
mod worker;

use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, Sender, SyncSender},
    },
    thread::{self, JoinHandle},
    time::Duration,
};

use events::Events;
use loom_domain::{
    Crossfade, DecodedFormat, Normalization, OutputDeviceId, PlaybackEvent, PlaybackQueue,
    QueueMove, QueuePlacement, RepeatMode, ShuffleSeed, SpatialAudio, StreamInterruption,
    StreamQuality, Track, TrackFailure, TrackId, Volume,
};
pub use recovery::StreamTiming;
pub use source::{OpenedTrack, Rendition, TrackSource};
use thiserror::Error;
use worker::Worker;

use crate::{AudioOutput, Codecs, NativePlayer, OutputError};

const ENGINE_THREAD_NAME: &str = "loom-audio-engine";
const EVENT_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Play(PlaybackQueue),
    Cue {
        queue: PlaybackQueue,
        position: Duration,
    },
    Pause,
    Resume,
    Retry,
    Seek(Duration),
    Next,
    Previous,
    JumpTo(TrackId),
    Stop,
    SetRepeat(RepeatMode),
    EnableShuffle(ShuffleSeed),
    DisableShuffle,
    SetVolume(Volume),
    SetStreamQuality(StreamQuality),
    SetNormalization(Normalization),
    SetSpatialAudio(SpatialAudio),
    SetCrossfade(Crossfade),
    Insert {
        tracks: Vec<Track>,
        placement: QueuePlacement,
    },
    SetOutputDevice(Option<OutputDeviceId>),
    MoveUpcoming(QueueMove),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum EngineError {
    #[error(transparent)]
    Output(#[from] OutputError),
    #[error("failed to start the playback engine thread")]
    Thread,
    #[error("playback engine has stopped")]
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Generation(u64);

impl Generation {
    fn next(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Report {
    Ready {
        position: Duration,
        format: DecodedFormat,
    },
    Failed(TrackFailure),
    Interrupted(StreamInterruption),
}

enum Message {
    Command(Command),
    Decoder {
        generation: Generation,
        report: Report,
    },
    Shutdown,
}

#[derive(Default)]
pub struct EngineOptions {
    pub timing: StreamTiming,
    pub native: Option<Box<dyn NativePlayer>>,
}

pub struct Engine {
    offers_spatial_audio: bool,
    inbox: Sender<Message>,
    thread: Option<JoinHandle<()>>,
}

impl Engine {
    /// # Errors
    ///
    /// Returns [`EngineError`] when the engine thread cannot be spawned or the
    /// audio output cannot be opened on it.
    #[tracing::instrument(skip_all)]
    pub fn spawn<F, O, S>(
        open_output: F,
        source: S,
        codecs: Arc<Codecs>,
    ) -> Result<(Self, Receiver<PlaybackEvent>), EngineError>
    where
        F: FnMut(Option<&OutputDeviceId>) -> Result<O, OutputError> + Send + 'static,
        O: AudioOutput + 'static,
        S: TrackSource + 'static,
    {
        Self::spawn_with(open_output, source, codecs, EngineOptions::default())
    }

    /// # Errors
    ///
    /// Returns [`EngineError`] when the engine thread cannot be spawned or the
    /// audio output cannot be opened on it.
    #[tracing::instrument(skip_all)]
    pub fn spawn_with<F, O, S>(
        open_output: F,
        source: S,
        codecs: Arc<Codecs>,
        options: EngineOptions,
    ) -> Result<(Self, Receiver<PlaybackEvent>), EngineError>
    where
        F: FnMut(Option<&OutputDeviceId>) -> Result<O, OutputError> + Send + 'static,
        O: AudioOutput + 'static,
        S: TrackSource + 'static,
    {
        let (inbox, messages) = mpsc::channel();
        let (event_sender, events) = mpsc::sync_channel(EVENT_CAPACITY);
        let (opened_sender, opened) = mpsc::sync_channel(1);
        let reports = inbox.clone();
        let source: Arc<dyn TrackSource> = Arc::new(source);
        let span = tracing::Span::current();
        let offers_spatial_audio = options.native.is_some();
        let thread = thread::Builder::new()
            .name(ENGINE_THREAD_NAME.into())
            .spawn(move || {
                span.in_scope(|| {
                    let mut open_output = open_output;
                    let Some(output) = open_on_engine_thread(&mut open_output, &opened_sender)
                    else {
                        return;
                    };
                    Worker::new(
                        output,
                        Box::new(open_output),
                        source,
                        codecs,
                        messages,
                        reports,
                        Events::new(event_sender),
                    )
                    .with_timing(options.timing)
                    .with_native(options.native)
                    .run();
                });
            })
            .map_err(|error| {
                tracing::error!(%error, "failed to spawn the playback engine");
                EngineError::Thread
            })?;
        let engine = Self {
            offers_spatial_audio,
            inbox,
            thread: Some(thread),
        };
        match opened.recv() {
            Ok(Ok(())) => {
                tracing::info!("playback engine started");
                Ok((engine, events))
            }
            Ok(Err(error)) => Err(error.into()),
            Err(_) => Err(EngineError::Thread),
        }
    }

    #[must_use]
    pub fn offers_spatial_audio(&self) -> bool {
        self.offers_spatial_audio
    }

    /// # Errors
    ///
    /// Returns [`EngineError::Stopped`] when the engine thread is no longer
    /// running.
    pub fn send(&self, command: Command) -> Result<(), EngineError> {
        self.inbox
            .send(Message::Command(command))
            .map_err(|_| EngineError::Stopped)
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        if self.inbox.send(Message::Shutdown).is_err() {
            tracing::debug!("playback engine already stopped");
        }
        let Some(thread) = self.thread.take() else {
            return;
        };
        if thread.join().is_err() {
            tracing::error!("playback engine thread panicked");
        }
    }
}

fn open_on_engine_thread<F, O>(
    open_output: &mut F,
    opened: &SyncSender<Result<(), OutputError>>,
) -> Option<O>
where
    F: FnMut(Option<&OutputDeviceId>) -> Result<O, OutputError>,
{
    let outcome = open_output(None);
    let report = outcome.as_ref().map(drop).map_err(|error| *error);
    if let Err(error) = &report {
        tracing::error!(%error, "audio output failed to open");
    }
    if opened.send(report).is_err() {
        tracing::debug!("engine spawner is gone");
        return None;
    }
    outcome.ok()
}
