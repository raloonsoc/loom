mod bookmarks;
mod events;
mod format_badge;
mod media_requests;
mod output_picker;
mod queue_edits;
mod queue_sync;
mod scrobbling;
mod shortcuts;
mod side_panel;
mod up_next;
mod view;
mod volume;

#[cfg(test)]
pub(super) mod tests;

use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{
    AlbumId, DecodedFormat, ModeMemory, Normalization, PlaybackEvent, PlaybackQueue, PlaybackState,
    RepeatMode, Settings, ShuffleMode, ShuffleSeed, StreamQuality, Track, TrackId, Volume,
};
use rune::{Live, LiveText};

use super::Shell;
use super::library::PageId;
use super::saves::Saves;
use crate::background::Background;
use crate::{CoverArea, Marquee, MusicLibrary, Playback, PlaybackControl, Task};
use scrobbling::Listening;

#[cfg(test)]
pub(super) use events::{EVENT_POLL_INTERVAL, EVENTS_TASK};
pub(super) use shortcuts::on_playback_keys;
pub(super) use view::render;
pub(in crate::shell) use volume::volume_at;

pub(super) const COVER_AREA: CoverArea = CoverArea::new("player-bar");

const TITLE_MARQUEE_KEY: &str = "player-title-marquee";
const SECONDS_PER_MINUTE: u64 = 60;

#[derive(Clone, Copy)]
struct PlayerPreferences {
    volume: Volume,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    stream_quality: StreamQuality,
    normalization: Normalization,
}

impl From<Settings> for PlayerPreferences {
    fn from(settings: Settings) -> Self {
        let (shuffle, repeat) = match settings.mode_memory {
            ModeMemory::Remember => (settings.shuffle, settings.repeat),
            ModeMemory::Forget => (ShuffleMode::default(), RepeatMode::default()),
        };
        Self {
            volume: settings.volume,
            shuffle,
            repeat,
            stream_quality: settings.stream_quality,
            normalization: settings.normalization,
        }
    }
}

#[derive(PartialEq, Eq)]
struct PlayedStream {
    track: TrackId,
    format: DecodedFormat,
    quality: StreamQuality,
}

pub(super) struct Player {
    control: Arc<dyn PlaybackControl>,
    receiver: Option<Receiver<PlaybackEvent>>,
    listener: Option<Task>,
    library: Arc<dyn MusicLibrary>,
    background: Background<Shell>,
    saves: Saves,
    owner: PageId,
    tracks: HashMap<TrackId, Track>,
    now: Option<TrackId>,
    state: PlaybackState,
    position: Duration,
    played: Vec<TrackId>,
    upcoming: Vec<TrackId>,
    queue_revision: u64,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    seeking: bool,
    progress: Live<f32>,
    elapsed: LiveText,
    volume_level: Live<f32>,
    volume_fraction: Live<f32>,
    volume: Volume,
    muted_from: Option<Volume>,
    pending_volume: Option<volume::PendingVolume>,
    stream_quality: StreamQuality,
    stream_format: Option<PlayedStream>,
    output: output_picker::OutputPicker,
    marquee: Marquee,
    listening: Option<Listening>,
    bookmarks: bookmarks::Bookmarks,
    queue_sync: queue_sync::QueueSync,
    restore_task: Option<Task>,
    periodic_queue_task: Option<Task>,
    panel: side_panel::PanelTab,
}

impl Player {
    pub(super) fn new(
        playback: Playback,
        settings: Settings,
        library: Arc<dyn MusicLibrary>,
        background: Background<Shell>,
        saves: Saves,
        owner: PageId,
    ) -> Self {
        let Playback { control, events } = playback;
        let PlayerPreferences {
            volume,
            shuffle,
            repeat,
            stream_quality,
            normalization,
        } = settings.into();
        let player = Self {
            control,
            receiver: Some(events),
            listener: None,
            library,
            background,
            saves,
            owner,
            tracks: HashMap::new(),
            now: None,
            state: PlaybackState::Stopped,
            position: Duration::ZERO,
            played: Vec::new(),
            upcoming: Vec::new(),
            queue_revision: 0,
            shuffle,
            repeat,
            seeking: false,
            progress: Live::new(0.0),
            elapsed: LiveText::new(format_duration(Duration::ZERO)),
            volume_level: Live::new(f32::from(volume.percent())),
            volume_fraction: Live::new(
                f32::from(volume.percent()) / f32::from(volume::MAX_VOLUME_PERCENT),
            ),
            volume,
            muted_from: None,
            pending_volume: None,
            stream_quality,
            stream_format: None,
            output: output_picker::OutputPicker::default(),
            marquee: Marquee::new(TITLE_MARQUEE_KEY),
            listening: None,
            bookmarks: bookmarks::Bookmarks::default(),
            queue_sync: queue_sync::QueueSync::default(),
            restore_task: None,
            periodic_queue_task: None,
            panel: side_panel::PanelTab::default(),
        };
        if volume != Volume::default() {
            player.send(Command::SetVolume(volume));
        }
        if stream_quality != StreamQuality::default() {
            player.send(Command::SetStreamQuality(stream_quality));
        }
        if normalization != Normalization::default() {
            player.send(Command::SetNormalization(normalization));
        }
        player
    }

    fn send(&self, command: Command) {
        if let Err(error) = self.control.send(command) {
            tracing::error!(%error, "the playback engine is not running");
        }
    }

    pub(super) fn set_stream_quality(&mut self, quality: StreamQuality) {
        self.stream_quality = quality;
        self.send(Command::SetStreamQuality(quality));
    }

    pub(super) fn set_normalization(&self, normalization: Normalization) {
        self.send(Command::SetNormalization(normalization));
    }

    pub(super) const fn modes(&self) -> (ShuffleMode, RepeatMode) {
        (self.shuffle, self.repeat)
    }

    fn current(&self) -> Option<&Track> {
        self.now.as_ref().and_then(|id| self.tracks.get(id))
    }

    #[must_use]
    pub(super) fn now_playing(&self) -> Option<(TrackId, PlaybackState)> {
        let track = self.current()?;
        track.album_id.as_ref()?;
        Some((track.id.clone(), self.state))
    }

    #[must_use]
    pub(in crate::shell) fn now_playing_album(&self) -> Option<(AlbumId, PlaybackState)> {
        Some((self.current()?.album_id.clone()?, self.state))
    }

    fn duration(&self) -> Option<Duration> {
        self.current().and_then(|track| track.duration)
    }

    fn show_position(&mut self, position: Duration) {
        let second_changed = self.position.as_secs() != position.as_secs();
        self.position = position;
        if second_changed {
            self.elapsed.set(format_duration(position));
        }
        if !self.seeking {
            let fraction = self
                .duration()
                .filter(|duration| !duration.is_zero())
                .map_or(0.0, |duration| {
                    (position.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
                });
            self.progress.set(fraction);
        }
    }

    fn play(&mut self, tracks: Vec<Track>, start: usize) {
        let mut queue = match PlaybackQueue::new(tracks.clone(), start) {
            Ok(queue) => queue,
            Err(error) => {
                tracing::warn!(%error, "could not build the playback queue");
                return;
            }
        };
        self.tracks = tracks
            .into_iter()
            .map(|track| (track.id.clone(), track))
            .collect();
        self.restore_task = None;
        queue.set_repeat(self.repeat);
        if self.shuffle == ShuffleMode::On {
            queue.enable_shuffle(random_seed());
        }
        self.send(Command::Play(queue));
    }
}

impl Shell {
    pub(super) fn player(&self) -> Option<&Player> {
        self.browser()?.player.as_ref()
    }

    pub(super) fn player_mut(&mut self) -> Option<&mut Player> {
        self.browser_mut()?.player.as_mut()
    }

    #[must_use]
    pub fn now_playing(&self) -> Option<(TrackId, PlaybackState)> {
        self.player()?.now_playing()
    }

    #[must_use]
    pub(in crate::shell) fn now_playing_album(&self) -> Option<(AlbumId, PlaybackState)> {
        self.player()?.now_playing_album()
    }

    pub fn play_tracks(&mut self, tracks: Vec<Track>, start: usize) {
        if let Some(player) = self.player_mut() {
            player.play(tracks, start);
        }
    }

    pub(in crate::shell) fn play_tracks_at(
        &mut self,
        tracks: Vec<Track>,
        start: usize,
        position: Duration,
    ) {
        self.play_tracks(tracks, start);
        if !position.is_zero() {
            self.send_playback(Command::Seek(position));
        }
    }

    pub fn shuffle_tracks(&mut self, tracks: Vec<Track>) {
        let Some(count) = u64::try_from(tracks.len()).ok().filter(|&count| count > 0) else {
            return;
        };
        let start = usize::try_from(random_seed().0 % count).unwrap_or_default();
        let Some(player) = self.player_mut() else {
            return;
        };
        let changed = player.shuffle == ShuffleMode::Off;
        if changed {
            player.shuffle = ShuffleMode::On;
        }
        player.play(tracks, start);
        if changed {
            self.save_playback_modes();
        }
    }

    fn save_playback_modes(&mut self) {
        if self.settings.mode_memory == ModeMemory::Remember
            && let Some(player) = self.player()
        {
            let (shuffle, repeat) = (player.shuffle, player.repeat);
            if (self.settings.shuffle, self.settings.repeat) != (shuffle, repeat) {
                self.change_settings(|settings| {
                    settings.shuffle = shuffle;
                    settings.repeat = repeat;
                });
            }
        }
    }
}

fn random_seed() -> ShuffleSeed {
    ShuffleSeed(RandomState::new().hash_one(()))
}

fn format_duration(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}
