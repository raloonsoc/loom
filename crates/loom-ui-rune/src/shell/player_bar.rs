pub(super) mod backdrop;
mod events;
pub(super) mod format_badge;
pub(super) mod lyrics;
pub(in crate::shell) mod output_picker;
mod sheet;
mod shortcuts;
mod side_panel;
mod up_next;
pub(super) mod view;
mod volume;

#[cfg(test)]
mod tests;

use std::cell::Cell;
use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{
    AlbumId, DecodedFormat, ModeMemory, Normalization, PlaybackEvent, PlaybackQueue, PlaybackState,
    QueuePlacement, RepeatMode, Settings, ShuffleMode, ShuffleSeed, StreamQuality, Track, TrackId,
    Volume,
};
use rune::{Live, LiveText};

use super::Shell;
use super::immersive::Immersion;
use super::library::PageId;
use crate::background::Background;
use crate::{CoverArea, Marquee, Playback, PlaybackControl, Task};

#[cfg(test)]
pub(super) use events::EVENT_POLL_INTERVAL;
pub(in crate::shell) use sheet::NOW_PLAYING_LABEL;
#[cfg(test)]
pub(in crate::shell) use side_panel::PanelTab;
#[cfg(test)]
pub(in crate::shell) use sheet::{
    COLLAPSE_KEY, SHEET_KEY, SHEET_SLIDE, TRACK_REVEAL, TRACK_REVEAL_KEY,
};
pub(super) use shortcuts::on_playback_keys;
pub(super) use view::render;

pub(in crate::shell) fn render_sheet(
    shell: &Shell,
    browser: &super::library::Browser,
    cx: &rune::Cx<Shell>,
    theme: &crate::ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> Option<rune::El> {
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
    tracks: HashMap<TrackId, Track>,
    now: Option<TrackId>,
    state: PlaybackState,
    position: Duration,
    played: Vec<TrackId>,
    upcoming: Vec<TrackId>,
    pub(in crate::shell) sheet: Sheet,
    sheet_since: SystemTime,
    sheet_from: f32,
    sheet_closing: Option<Task>,
    pub(super) panel: side_panel::PanelTab,
    pub(super) lyrics: Option<lyrics::TrackLyrics>,
    pub(super) lyrics_view: lyrics::LyricsView,
    lyrics_fetch: Option<Task>,
    pub(super) backdrop: backdrop::Backdrop,
    immersion: Cell<Immersion>,
    shuffle: ShuffleMode,
    repeat: RepeatMode,
    seeking: bool,
    progress: Live<f32>,
    elapsed: LiveText,
    remaining: LiveText,
    volume: Volume,
    muted_from: Option<Volume>,
    pending_volume: Option<volume::PendingVolume>,
    stream_quality: StreamQuality,
    stream_format: Option<PlayedStream>,
    output: output_picker::OutputPicker,
    marquee: Marquee,
    sheet_title_marquee: Marquee,
    sheet_subtitle_marquee: Marquee,
    hovered_artist: Option<(TrackId, usize)>,
}

impl Player {
    pub(super) fn new(
        playback: Playback,
        settings: Settings,
        owner: PageId,
        background: Background<Shell>,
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
            tracks: HashMap::new(),
            now: None,
            state: PlaybackState::Stopped,
            position: Duration::ZERO,
            played: Vec::new(),
            upcoming: Vec::new(),
            sheet: Sheet::Closed,
            sheet_since: SystemTime::UNIX_EPOCH,
            sheet_from: 0.0,
            sheet_closing: None,
            panel: side_panel::PanelTab::default(),
            lyrics: None,
            lyrics_view: lyrics::LyricsView::default(),
            lyrics_fetch: None,
            backdrop: backdrop::Backdrop::new(owner, background),
            immersion: Cell::new(Immersion::default()),
            shuffle,
            repeat,
            seeking: false,
            progress: Live::new(0.0),
            elapsed: LiveText::new(format_duration(Duration::ZERO)),
            remaining: LiveText::new(UNKNOWN_TIME.to_owned()),
            volume,
            muted_from: None,
            pending_volume: None,
            stream_quality,
            stream_format: None,
            output: output_picker::OutputPicker::default(),
            marquee: Marquee::new(TITLE_MARQUEE_KEY),
            sheet_title_marquee: Marquee::new(SHEET_TITLE_MARQUEE_KEY),
            sheet_subtitle_marquee: Marquee::new(SHEET_SUBTITLE_MARQUEE_KEY),
            hovered_artist: None,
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

    fn show_position(&mut self, position: Duration) -> bool {
        let second_changed = self.position.as_secs() != position.as_secs();
        self.position = position;
        if second_changed {
            self.elapsed.set(format_duration(position));
            self.remaining.set(self.remaining_label());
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
        self.follow_lyrics()
    }

    fn remaining_label(&self) -> String {
        self.duration().map_or_else(
            || self.total_label().to_string(),
            |duration| {
                format!(
                    "-{}",
                    format_duration(duration.saturating_sub(self.position))
                )
            },
        )
    }

    fn total_label(&self) -> String {
        if self.current().is_some_and(Track::is_live) {
            return LIVE_LABEL.to_owned();
        }
        self.duration().map_or_else(
            || UNKNOWN_TIME.to_owned(),
            format_duration,
        )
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
        queue.set_repeat(self.repeat);
        if self.shuffle == ShuffleMode::On {
            queue.enable_shuffle(random_seed());
        }
        self.send(Command::Play(queue));
    }

    fn insert(&mut self, tracks: Vec<Track>, placement: QueuePlacement) {
        if tracks.is_empty() {
            return;
        }
        if self.state == PlaybackState::Stopped {
            self.play(tracks, 0);
            return;
        }
        self.tracks
            .extend(tracks.iter().map(|track| (track.id.clone(), track.clone())));
        self.send(Command::Insert { tracks, placement });
    }
}

impl Shell {
    fn player(&self) -> Option<&Player> {
        self.browser()?.player.as_ref()
    }

    fn player_mut(&mut self) -> Option<&mut Player> {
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

    pub fn play_next(&mut self, tracks: Vec<Track>) {
        if let Some(player) = self.player_mut() {
            player.insert(tracks, QueuePlacement::Next);
        }
    }

    pub fn add_to_queue(&mut self, tracks: Vec<Track>) {
        if let Some(player) = self.player_mut() {
            player.insert(tracks, QueuePlacement::Last);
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
