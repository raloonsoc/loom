pub(in crate::shell) mod backdrop;
mod bookmarks;
mod events;
mod format_badge;
mod history;
mod lyrics;
mod media_requests;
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
pub(super) mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{
    AlbumId, Crossfade, DecodedFormat, HistoryRecording, ModeMemory, Normalization, PanelShare,
    PlaybackEvent, PlaybackQueue, PlaybackState, RepeatMode, Settings, ShuffleMode, ShuffleSeed,
    SpatialAudio, StreamQuality, Track, TrackId, Volume,
};
use rune::{Cx, El, Live, LiveText};

use super::Shell;
use super::immersive::Immersion;
use super::library::PageId;
use super::saves::Saves;
use crate::background::Background;
use crate::{CoverArea, ListeningHistory, Marquee, MusicLibrary, Playback, PlaybackControl, Task};
use history::Hearing;
use scrobbling::Listening;

#[cfg(test)]
pub(super) use crate::background::manual::EVENT_POLL_INTERVAL;
#[cfg(test)]
pub(super) use events::EVENTS_TASK;
pub(in crate::shell) use sheet::NOW_PLAYING_LABEL;
#[cfg(test)]
pub(in crate::shell) use sheet::SHEET_COVER_KEY;
#[cfg(test)]
pub(in crate::shell) use sheet::{
    COLLAPSE_KEY, SHEET_KEY, SHEET_SLIDE, TRACK_REVEAL, TRACK_REVEAL_KEY,
};
pub(super) use shortcuts::on_playback_keys;
#[cfg(test)]
pub(in crate::shell) use side_panel::{LYRICS_TAB_ID, PanelTab};
#[cfg(test)]
pub(in crate::shell) use view::BAR_COVER_KEY;
#[cfg(test)]
pub(in crate::shell) use view::EXPAND_KEY;
pub(super) use view::render;
pub(in crate::shell) use volume::{tap_on_volume_limit, volume_at};

pub(in crate::shell) fn render_sheet(
    shell: &Shell,
    browser: &super::library::Browser,
    cx: &Cx<Shell>,
    theme: &crate::ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> Option<El> {
    sheet::render(shell, browser, cx, theme, scale, immersion)
}

pub(super) const COVER_AREA: CoverArea = CoverArea::new("player-bar");

const TITLE_MARQUEE_KEY: &str = "player-title-marquee";
const SHEET_TITLE_MARQUEE_KEY: &str = "now-playing-title-marquee";
const SHEET_SUBTITLE_MARQUEE_KEY: &str = "now-playing-subtitle-marquee";
const UNKNOWN_TIME: &str = "–:––";
const LIVE_LABEL: &str = "LIVE";
const SECONDS_PER_MINUTE: u64 = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::shell) enum Sheet {
    #[default]
    Closed,
    Open,
    Closing,
}

#[derive(Clone, Copy)]
struct PlayerPreferences {
    volume: Volume,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    stream_quality: StreamQuality,
    normalization: Normalization,
    spatial_audio: SpatialAudio,
    crossfade: Crossfade,
    recording: HistoryRecording,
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
            spatial_audio: settings.spatial_audio,
            crossfade: settings.crossfade,
            recording: settings.history_recording,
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
    requested: Option<TrackId>,
    requested_position: Duration,
    state: PlaybackState,
    stream_status: stream_status::StreamStatus,
    position: Duration,
    played: Vec<TrackId>,
    upcoming: Vec<TrackId>,
    pub(in crate::shell) sheet: Sheet,
    sheet_since: SystemTime,
    sheet_from: f32,
    sheet_closing: Option<Task>,
    pub(super) lyrics: Option<lyrics::TrackLyrics>,
    pub(super) lyrics_view: lyrics::LyricsView,
    lyrics_fetch: Option<Task>,
    pub(super) backdrop: backdrop::Backdrop,
    immersion: Cell<Immersion>,
    queue_revision: u64,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    seeking: bool,
    progress: Live<f32>,
    elapsed: LiveText,
    remaining: LiveText,
    volume_level: Live<f32>,
    volume_fraction: Live<f32>,
    volume: Volume,
    muted_from: Option<Volume>,
    pending_volume: Option<volume::PendingVolume>,
    stream_quality: StreamQuality,
    stream_format: Option<PlayedStream>,
    output: output_picker::OutputPicker,
    marquee: Marquee,
    sheet_title_marquee: Marquee,
    sheet_subtitle_marquee: Marquee,
    listening: Option<Listening>,
    hearing: Option<Hearing>,
    history: Arc<dyn ListeningHistory>,
    recording: HistoryRecording,
    bookmarks: bookmarks::Bookmarks,
    queue_sync: queue_sync::QueueSync,
    restore_task: Option<Task>,
    periodic_queue_task: Option<Task>,
    panel: side_panel::PanelTab,
    panel_draft: Option<PanelShare>,
}

impl Player {
    pub(super) fn new(
        playback: Playback,
        settings: Settings,
        library: Arc<dyn MusicLibrary>,
        background: Background<Shell>,
        saves: Saves,
        owner: PageId,
        history: Arc<dyn ListeningHistory>,
    ) -> Self {
        let Playback { control, events } = playback;
        let PlayerPreferences {
            volume,
            shuffle,
            repeat,
            stream_quality,
            normalization,
            spatial_audio,
            crossfade,
            recording,
        } = settings.into();
        let backdrop = backdrop::Backdrop::new(owner, background.clone());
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
            requested: None,
            requested_position: Duration::ZERO,
            state: PlaybackState::Stopped,
            stream_status: stream_status::StreamStatus::default(),
            position: Duration::ZERO,
            played: Vec::new(),
            upcoming: Vec::new(),
            sheet: Sheet::Closed,
            sheet_since: SystemTime::UNIX_EPOCH,
            sheet_from: 0.0,
            sheet_closing: None,
            lyrics: None,
            lyrics_view: lyrics::LyricsView::default(),
            lyrics_fetch: None,
            backdrop,
            immersion: Cell::new(Immersion::default()),
            queue_revision: 0,
            shuffle,
            repeat,
            seeking: false,
            progress: Live::new(0.0),
            elapsed: LiveText::new(format_duration(Duration::ZERO)),
            remaining: LiveText::new(UNKNOWN_TIME.to_owned()),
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
            sheet_title_marquee: Marquee::new(SHEET_TITLE_MARQUEE_KEY),
            sheet_subtitle_marquee: Marquee::new(SHEET_SUBTITLE_MARQUEE_KEY),
            listening: None,
            hearing: None,
            history,
            recording,
            bookmarks: bookmarks::Bookmarks::default(),
            queue_sync: queue_sync::QueueSync::default(),
            restore_task: None,
            periodic_queue_task: None,
            panel: side_panel::PanelTab::default(),
            panel_draft: None,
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
        if spatial_audio != SpatialAudio::default() {
            player.send(Command::SetSpatialAudio(spatial_audio));
        }
        if crossfade != Crossfade::OFF {
            player.send(Command::SetCrossfade(crossfade));
        }
        player
    }

    fn send(&self, command: Command) {
        self.note_departure(&command);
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

    pub(super) fn set_crossfade(&self, crossfade: Crossfade) {
        self.send(Command::SetCrossfade(crossfade));
    }

    pub(super) fn set_spatial_audio(&self, spatial_audio: SpatialAudio) {
        self.send(Command::SetSpatialAudio(spatial_audio));
    }

    pub(super) fn offers_spatial_audio(&self) -> bool {
        self.control.offers_spatial_audio()
    }

    pub(super) const fn modes(&self) -> (ShuffleMode, RepeatMode) {
        (self.shuffle, self.repeat)
    }

    pub(super) fn current(&self) -> Option<&Track> {
        let id = if self.stream_status.health.is_disrupted() {
            self.requested.as_ref().or(self.now.as_ref())
        } else {
            self.now.as_ref()
        }?;
        self.tracks.get(id)
    }

    fn is_waiting_for_requested(&self) -> bool {
        self.requested.is_some() && self.requested != self.now
    }

    fn displayed_position(&self) -> Duration {
        if self.stream_status.health.is_disrupted() && self.is_waiting_for_requested() {
            self.requested_position
        } else {
            self.position
        }
    }

    fn seek_position(&self) -> Duration {
        if self.is_waiting_for_requested() {
            self.requested_position
        } else {
            self.position
        }
    }

    fn sync_display(&mut self) {
        let position = self.displayed_position();
        self.elapsed.set(format_duration(position));
        self.remaining.set(self.remaining_label());
        self.progress.set(self.fraction_at(position));
    }

    fn fraction_at(&self, position: Duration) -> f32 {
        self.duration()
            .filter(|duration| !duration.is_zero())
            .map_or(0.0, |duration| {
                (position.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
            })
    }

    fn clear_stream_status(&mut self) {
        self.stream_status.clear();
        self.sync_display();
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

    fn show_seek_position(&mut self, position: Duration) -> bool {
        if self.state == PlaybackState::Stopped {
            return false;
        }
        if self.is_waiting_for_requested() {
            self.requested_position = position;
            self.sync_display();
            return false;
        }
        self.show_position(position)
    }

    fn show_position(&mut self, position: Duration) -> bool {
        let second_changed = self.position.as_secs() != position.as_secs();
        self.position = position;
        let showing_requested =
            self.stream_status.health.is_disrupted() && self.is_waiting_for_requested();
        if !showing_requested {
            if second_changed {
                self.elapsed.set(format_duration(position));
                self.remaining.set(self.remaining_label());
            }
            if !self.seeking {
                let fraction = self.fraction_at(position);
                if (fraction - self.progress.get()).abs() >= view::PROGRESS_STEP {
                    self.progress.set(fraction);
                }
            }
        }
        self.follow_lyrics() && self.lyrics_shown()
    }

    fn remaining_label(&self) -> String {
        let position = self.displayed_position();
        self.duration().map_or_else(
            || self.total_label(),
            |duration| format!("-{}", format_duration(duration.saturating_sub(position))),
        )
    }

    fn total_label(&self) -> String {
        if self.current().is_some_and(Track::is_live) {
            return LIVE_LABEL.to_owned();
        }
        self.duration()
            .map_or_else(|| UNKNOWN_TIME.to_owned(), format_duration)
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
        self.requested = queue.current().map(|track| track.id.clone());
        self.requested_position = Duration::ZERO;
        self.stream_status.clear();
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
            if let Some(player) = self.player_mut() {
                player.show_seek_position(position);
            }
            self.media_changed();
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

pub(in crate::shell) fn random_seed() -> ShuffleSeed {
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
