use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

mod backdrop;
mod bookmarks;
mod engine_events;
mod format_badge;
mod lyrics;
mod media_requests;
mod modes;
mod output_picker;
mod queue_edits;
mod queue_sync;
mod scrobbling;
mod sheet;
mod shortcuts;
mod side_panel;
mod stream_status;
mod up_next;
mod view;
mod volume;

#[cfg(test)]
pub(super) use backdrop::BACKDROP_ID;
pub(super) use output_picker::OutputChosen;
pub(super) use sheet::NOW_PLAYING_LABEL;
#[cfg(test)]
pub(super) use sheet::{COLLAPSE_ID, SHEET_ID, SHEET_SLIDE, TRACK_REVEAL, TRACK_REVEAL_ID};
pub(super) use shortcuts::PlayerShortcut;
#[cfg(test)]
pub(super) use view::ARTIST_LINK_ID;
#[cfg(test)]
pub(super) use view::VOLUME_ID;

use gpui_kit::component::slider::{SliderEvent, SliderState};
use gpui_kit::{
    AppContext, Context, Entity, EventEmitter, FontFeatures, Subscription, Task, Window,
};
use loom_audio::Command;
use loom_domain::{
    AlbumId, DecodedFormat, ModeMemory, Normalization, PlaybackQueue, PlaybackState, RepeatMode,
    Settings, ShuffleMode, StreamQuality, Track, TrackId, Volume,
};

use super::cover_cache::CoverCache;
use super::immersive::Immersion;
use super::media_bridge::MediaUpdate;
use super::scrobble_sync::ScrobbleSync;
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playback::{Playback, PlaybackControl};
use backdrop::Backdrop;
use bookmarks::Bookmarks;
pub(super) use engine_events::drain;
use lyrics::{LyricsView, TrackLyrics};
use modes::random_seed;
use output_picker::OutputPicker;
use queue_sync::QueueSync;
use scrobbling::Listening;
use side_panel::PanelTab;
use stream_status::StreamStatus;
use volume::PendingVolume;

pub(super) const PREVIOUS_ID: &str = "player-previous";
pub(super) const TOGGLE_ID: &str = "player-toggle";
pub(super) const NEXT_ID: &str = "player-next";
pub(super) const SHUFFLE_ID: &str = "player-shuffle";
pub(super) const REPEAT_ID: &str = "player-repeat";
pub(super) const PROGRESS_ID: &str = "player-progress";
pub(super) const EXPAND_ID: &str = "player-expand";
const TABULAR_FIGURES: &str = "tnum";

pub(super) const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(16);
const PROGRESS_RESOLUTION: f32 = 1_000.0;
const MAX_VOLUME_PERCENT: u8 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NowPlaying {
    pub(super) album: AlbumId,
    pub(super) track: TrackId,
    pub(super) state: PlaybackState,
}

pub(super) struct NowPlayingChanged(pub(super) Option<NowPlaying>);

pub(super) struct SheetChanged;

pub(super) struct MediaChanged(pub(super) Option<MediaUpdate>);

pub(super) struct VolumeChanged(pub(super) Volume);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Sheet {
    #[default]
    Closed,
    Open,
    Closing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ModesChanged {
    pub(super) shuffle: ShuffleMode,
    pub(super) repeat: RepeatMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PlayerPreferences {
    pub(super) volume: Volume,
    pub(super) shuffle: ShuffleMode,
    pub(super) repeat: RepeatMode,
    pub(super) stream_quality: StreamQuality,
    pub(super) normalization: Normalization,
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

#[derive(Debug, Clone, PartialEq, Eq)]
struct PlayedStream {
    track: TrackId,
    format: DecodedFormat,
    quality: StreamQuality,
}

pub(super) struct PlayerServices {
    pub(super) covers: Entity<CoverCache>,
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) lyrics: Arc<dyn LyricsIndex>,
    pub(super) scrobbles: Entity<ScrobbleSync>,
}

pub(super) struct PlayerBar {
    control: Arc<dyn PlaybackControl>,
    covers: Entity<CoverCache>,
    library: Arc<dyn MusicLibrary>,
    lyrics_index: Arc<dyn LyricsIndex>,
    scrobbles: Entity<ScrobbleSync>,
    tracks: HashMap<TrackId, Track>,
    pub(super) now: Option<TrackId>,
    requested: Option<TrackId>,
    pub(super) state: PlaybackState,
    stream_status: StreamStatus,
    pub(super) position: Duration,
    played: Vec<TrackId>,
    upcoming: Vec<TrackId>,
    pub(super) sheet: Sheet,
    sheet_since: Instant,
    sheet_from: f32,
    pub(super) immersion: Immersion,
    backdrop: Backdrop,
    sheet_closing: Option<Task<()>>,
    seeking: bool,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    progress: Entity<SliderState>,
    volume: Entity<SliderState>,
    muted_from: Option<Volume>,
    pending_volume: Option<PendingVolume>,
    output: OutputPicker,
    tabular: FontFeatures,
    panel: PanelTab,
    lyrics: Option<TrackLyrics>,
    lyrics_view: LyricsView,
    lyrics_fetch: Option<Task<()>>,
    listening: Option<Listening>,
    bookmarks: Bookmarks,
    queue_sync: QueueSync,
    stream_quality: StreamQuality,
    stream_format: Option<PlayedStream>,
    _events: Task<()>,
    _queue_tasks: [Task<()>; 2],
    _subscriptions: [Subscription; 3],
}

impl EventEmitter<NowPlayingChanged> for PlayerBar {}

impl EventEmitter<ModesChanged> for PlayerBar {}

impl EventEmitter<SheetChanged> for PlayerBar {}

impl EventEmitter<MediaChanged> for PlayerBar {}

impl EventEmitter<OutputChosen> for PlayerBar {}

impl EventEmitter<VolumeChanged> for PlayerBar {}

impl EventEmitter<super::album_tile::OpenArtist> for PlayerBar {}

impl PlayerBar {
    pub(super) fn new(
        playback: Playback,
        services: PlayerServices,
        preferences: PlayerPreferences,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let Playback { control, events } = playback;
        let PlayerServices {
            covers,
            library,
            lyrics: lyrics_index,
            scrobbles,
        } = services;
        let PlayerPreferences {
            volume: initial_volume,
            shuffle,
            repeat,
            stream_quality,
            normalization,
        } = preferences;
        let progress = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(PROGRESS_RESOLUTION)
                .step(1.0)
        });
        let volume = cx.new(|_| {
            SliderState::new()
                .min(0.0)
                .max(f32::from(MAX_VOLUME_PERCENT))
                .step(1.0)
                .default_value(f32::from(initial_volume.percent()))
        });
        let subscriptions = [
            cx.subscribe_in(&progress, window, |bar, _, event, window, cx| {
                bar.on_progress_slider(event, window, cx);
            }),
            cx.subscribe(&volume, |bar, _, event: &SliderEvent, cx| {
                bar.on_volume_slider(event, cx);
            }),
            cx.observe(&covers, |_, _, cx| cx.notify()),
        ];

        let bar = Self {
            control,
            covers,
            library,
            lyrics_index,
            scrobbles,
            tracks: HashMap::new(),
            now: None,
            requested: None,
            state: PlaybackState::Stopped,
            stream_status: StreamStatus::default(),
            position: Duration::ZERO,
            played: Vec::new(),
            upcoming: Vec::new(),
            sheet: Sheet::Closed,
            sheet_since: cx.background_executor().now(),
            sheet_from: 0.0,
            immersion: Immersion::default(),
            backdrop: Backdrop::default(),
            sheet_closing: None,
            seeking: false,
            shuffle,
            repeat,
            progress,
            volume,
            muted_from: None,
            pending_volume: None,
            output: OutputPicker::default(),
            tabular: FontFeatures(Arc::new(vec![(TABULAR_FIGURES.into(), 1)])),
            panel: PanelTab::default(),
            lyrics: None,
            lyrics_view: LyricsView::default(),
            lyrics_fetch: None,
            listening: None,
            bookmarks: Bookmarks::default(),
            queue_sync: QueueSync::default(),
            stream_quality,
            stream_format: None,
            _events: Self::listen(events, window, cx),
            _queue_tasks: [
                Self::restore_queue(window, cx),
                Self::save_queue_periodically(window, cx),
            ],
            _subscriptions: subscriptions,
        };
        if initial_volume != Volume::default() {
            bar.send(Command::SetVolume(initial_volume));
        }
        if stream_quality != StreamQuality::default() {
            bar.send(Command::SetStreamQuality(stream_quality));
        }
        if normalization != Normalization::default() {
            bar.set_normalization(normalization);
        }
        bar
    }

    pub(super) fn play(&mut self, tracks: Vec<Track>, start: usize) {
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
        self.requested = queue.current().map(|track| track.id.clone());
        self.stream_status.clear();
        queue.set_repeat(self.repeat);
        if self.shuffle == ShuffleMode::On {
            queue.enable_shuffle(random_seed());
        }
        self.send(Command::Play(queue));
    }

    pub(super) fn play_at(&mut self, tracks: Vec<Track>, start: usize, position: Duration) {
        self.play(tracks, start);
        if !position.is_zero() {
            self.send(Command::Seek(position));
        }
    }

    pub(super) fn play_shuffled(&mut self, tracks: Vec<Track>, cx: &mut Context<Self>) {
        let Some(count) = u64::try_from(tracks.len()).ok().filter(|&count| count > 0) else {
            return;
        };
        let start = usize::try_from(random_seed().0 % count).unwrap_or_default();
        if self.shuffle == ShuffleMode::Off {
            self.shuffle = ShuffleMode::On;
            self.modes_changed(cx);
        }
        self.play(tracks, start);
    }

    pub(super) const fn modes(&self) -> ModesChanged {
        ModesChanged {
            shuffle: self.shuffle,
            repeat: self.repeat,
        }
    }

    pub(super) fn now_playing(&self) -> Option<NowPlaying> {
        let track = self.current()?;
        Some(NowPlaying {
            album: track.album_id.clone()?,
            track: track.id.clone(),
            state: self.state,
        })
    }

    pub(super) fn toggle(&self) {
        if self.stream_status.health.is_interrupted() {
            self.send(Command::Retry);
            return;
        }
        self.send(match self.state {
            PlaybackState::Playing | PlaybackState::Loading => Command::Pause,
            PlaybackState::Paused | PlaybackState::Stopped => Command::Resume,
        });
    }

    fn jump_to(&self, track: TrackId) {
        self.send(Command::JumpTo(track));
    }

    pub(super) fn set_stream_quality(&mut self, quality: StreamQuality) {
        self.stream_quality = quality;
        self.send(Command::SetStreamQuality(quality));
    }

    pub(super) fn set_normalization(&self, normalization: Normalization) {
        self.send(Command::SetNormalization(normalization));
    }

    fn send(&self, command: Command) {
        if let Err(error) = self.control.send(command) {
            tracing::error!(%error, "the playback engine is not running");
        }
    }

    fn current(&self) -> Option<&Track> {
        let id = self.now.as_ref().or_else(|| {
            self.stream_status
                .health
                .is_disrupted()
                .then_some(self.requested.as_ref())
                .flatten()
        })?;
        self.tracks.get(id)
    }

    fn duration(&self) -> Option<Duration> {
        self.current().and_then(|track| track.duration)
    }
}

pub(super) fn volume_at(value: f32) -> Option<Volume> {
    (0..=MAX_VOLUME_PERCENT)
        .find(|percent| f32::from(*percent) >= value.round())
        .and_then(|percent| Volume::try_from(percent).ok())
}

#[cfg(test)]
pub(super) mod tests;
