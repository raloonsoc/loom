use std::cell::Cell;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{HeardTime, HistoryRecording, Listen, ListenEnd, Track, TrackId, TrackOrigin};

use super::{Player, Shell};

pub(super) struct Hearing {
    track: TrackId,
    length: Option<Duration>,
    heard: HeardTime,
    started_at: Option<SystemTime>,
    leaving: Cell<Option<ListenEnd>>,
}

impl Hearing {
    fn of(track: &Track) -> Option<Self> {
        (track.origin == TrackOrigin::Library).then(|| Self {
            track: track.id.clone(),
            length: track.duration,
            heard: HeardTime::default(),
            started_at: None,
            leaving: Cell::new(None),
        })
    }

    fn leave(&self, end: ListenEnd) {
        if self.leaving.get().is_none() {
            self.leaving.set(Some(end));
        }
    }

    fn into_listen(self) -> Option<Listen> {
        Some(Listen {
            started_at: self.started_at?,
            track: self.track,
            heard: self.heard.total(),
            length: self.length,
            end: self.leaving.get().unwrap_or(ListenEnd::Finished),
        })
    }
}

impl Player {
    pub(super) fn start_hearing(&mut self, track: &TrackId) {
        self.stop_hearing();
        if self.recording == HistoryRecording::On {
            self.hearing = self.tracks.get(track).and_then(Hearing::of);
        }
    }

    pub(in crate::shell) fn set_recording(&mut self, recording: HistoryRecording) {
        self.recording = recording;
        if recording == HistoryRecording::Off {
            self.hearing = None;
        }
    }

    pub(super) fn hear(&mut self, position: Duration) {
        let Some(hearing) = self.hearing.as_mut() else {
            return;
        };
        hearing.heard.observe(position);
        if hearing.started_at.is_none() && !hearing.heard.total().is_zero() {
            hearing.started_at = Some(SystemTime::now());
        }
    }

    pub(super) fn note_departure(&self, command: &Command) {
        let end = match command {
            Command::Next => ListenEnd::Skipped,
            Command::Play(_)
            | Command::Cue { .. }
            | Command::Previous
            | Command::JumpTo(_)
            | Command::Stop => ListenEnd::Other,
            _ => return,
        };
        if let Some(hearing) = &self.hearing {
            hearing.leave(end);
        }
    }

    pub(super) fn note_failure(&self, failed: &TrackId) {
        if let Some(hearing) = self.hearing.as_ref().filter(|heard| heard.track == *failed) {
            hearing.leave(ListenEnd::Other);
        }
    }

    pub(super) fn follow_queue(&mut self, current: Option<&TrackId>) {
        if self
            .hearing
            .as_ref()
            .is_some_and(|hearing| Some(&hearing.track) != current)
        {
            self.stop_hearing();
        }
    }

    pub(super) fn stop_hearing(&mut self) {
        let Some(listen) = self.hearing.take().and_then(Hearing::into_listen) else {
            return;
        };
        let history = Arc::clone(&self.history);
        self.saves.push(move || {
            if let Err(error) = history.keep(&listen) {
                tracing::warn!(%error, "could not keep the listen in the history");
            }
        });
    }
}

impl Shell {
    pub(in crate::shell) fn record_listen_before_close(&mut self) {
        let Some(player) = self.player_mut() else {
            return;
        };
        if let Some(hearing) = &player.hearing {
            hearing.leave(ListenEnd::Other);
        }
        player.stop_hearing();
    }
}
