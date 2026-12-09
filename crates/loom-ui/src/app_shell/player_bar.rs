use std::collections::HashMap;
use std::hash::{BuildHasher, RandomState};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, Instant};

mod backdrop;
mod bookmarks;
mod format_badge;
mod lyrics;
mod media_requests;
mod output_picker;
mod queue_edits;
mod queue_sync;
mod scrobbling;
mod sheet;
mod shortcuts;
mod side_panel;
mod up_next;
mod view;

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
    AlbumId, DecodedFormat, ModeMemory, Normalization, PlaybackEvent, PlaybackQueue, PlaybackState,
    RepeatMode, Settings, ShuffleMode, ShuffleSeed, StreamQuality, Track, TrackId, Volume,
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
use lyrics::{LyricsView, TrackLyrics};
use output_picker::OutputPicker;
use queue_sync::QueueSync;
use scrobbling::Listening;
use side_panel::PanelTab;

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
    pub(super) state: PlaybackState,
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
            state: PlaybackState::Stopped,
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

    fn toggle_shuffle(&mut self, cx: &mut Context<Self>) {
        let (shuffle, command) = match self.shuffle {
            ShuffleMode::Off => (ShuffleMode::On, Command::EnableShuffle(random_seed())),
            ShuffleMode::On => (ShuffleMode::Off, Command::DisableShuffle),
        };
        self.shuffle = shuffle;
        self.send(command);
        self.modes_changed(cx);
    }

    fn cycle_repeat(&mut self, cx: &mut Context<Self>) {
        self.repeat = match self.repeat {
            RepeatMode::Off => RepeatMode::All,
            RepeatMode::All => RepeatMode::One,
            RepeatMode::One => RepeatMode::Off,
        };
        self.send(Command::SetRepeat(self.repeat));
        self.modes_changed(cx);
    }

    fn modes_changed(&self, cx: &mut Context<Self>) {
        cx.emit(ModesChanged {
            shuffle: self.shuffle,
            repeat: self.repeat,
        });
        cx.notify();
    }

    pub(super) const fn modes(&self) -> ModesChanged {
        ModesChanged {
            shuffle: self.shuffle,
            repeat: self.repeat,
        }
    }

    fn listen(events: Receiver<PlaybackEvent>, window: &Window, cx: &Context<Self>) -> Task<()> {
        cx.spawn_in(window, async move |bar, cx| {
            loop {
                cx.background_executor().timer(EVENT_POLL_INTERVAL).await;
                let (received, open) = drain(&events);
                if received.is_empty() && open {
                    continue;
                }
                let updated = bar.update_in(cx, |bar, window, cx| {
                    let before = bar.now_playing();
                    let media_before = bar.media_key();
                    for event in received {
                        bar.receive(event, window, cx);
                    }
                    let after = bar.now_playing();
                    if after != before {
                        cx.emit(NowPlayingChanged(after));
                    }
                    if bar.media_key() != media_before {
                        bar.media_changed(cx);
                    }
                    bar.sync_queue(cx);
                    cx.notify();
                });
                if updated.is_err() || !open {
                    return;
                }
            }
        })
    }

    fn receive(&mut self, event: PlaybackEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event {
            PlaybackEvent::TrackStarted(track) => {
                self.leave_bookmarked_track(cx);
                self.begin_listening(&track, cx);
                self.now = Some(track);
                self.show_position(Duration::ZERO, window, cx);
                self.load_lyrics(cx);
                self.offer_resume(cx);
            }
            PlaybackEvent::StreamFormat { track, format } => {
                self.stream_format = Some(PlayedStream {
                    track,
                    format,
                    quality: self.stream_quality,
                });
            }
            PlaybackEvent::StateChanged(state) => {
                self.state = state;
                if matches!(state, PlaybackState::Paused | PlaybackState::Stopped) {
                    self.bookmark_position(cx);
                }
                self.queue_changed();
                self.announce(cx);
            }
            PlaybackEvent::Progress { position } => {
                self.count_listened(position, cx);
                self.show_position(position, window, cx);
            }
            PlaybackEvent::TrackFailed { track, reason } => {
                tracing::warn!(%track, ?reason, "a track could not be played");
            }
            PlaybackEvent::QueueChanged { played, upcoming } => {
                self.queue_changed();
                self.played = played;
                self.upcoming = upcoming;
            }
            PlaybackEvent::QueueFinished => {
                self.leave_bookmarked_track(cx);
                self.now = None;
                self.played.clear();
                self.upcoming.clear();
                self.set_sheet(Sheet::Closed, cx);
            }
        }
    }

    fn show_position(&mut self, position: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.position = position;
        self.follow_lyrics(cx);
        if self.seeking {
            return;
        }
        let value = self.progress_value(position);
        self.progress
            .update(cx, |slider, cx| slider.set_value(value, window, cx));
    }

    fn on_progress_slider(
        &mut self,
        event: &SliderEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SliderEvent::Change(_) => self.seeking = true,
            SliderEvent::Release(value) => {
                self.seeking = false;
                if let Some(target) = self.position_at(value.end()) {
                    self.seek_to(target, window, cx);
                }
            }
        }
    }

    fn seek_to(&mut self, target: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.send(Command::Seek(target));
        self.show_position(target, window, cx);
        self.media_changed(cx);
        cx.notify();
    }

    fn on_volume_slider(&self, event: &SliderEvent, cx: &mut Context<Self>) {
        match event {
            SliderEvent::Change(value) => {
                if let Some(volume) = volume_at(value.end()) {
                    self.send(Command::SetVolume(volume));
                }
            }
            SliderEvent::Release(value) => {
                if let Some(volume) = volume_at(value.end()) {
                    self.send(Command::SetVolume(volume));
                    cx.emit(VolumeChanged(volume));
                }
            }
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
        self.now.as_ref().and_then(|id| self.tracks.get(id))
    }

    fn duration(&self) -> Option<Duration> {
        self.current().and_then(|track| track.duration)
    }

    fn progress_value(&self, position: Duration) -> f32 {
        self.duration()
            .filter(|duration| !duration.is_zero())
            .map_or(0.0, |duration| {
                (position.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
                    * PROGRESS_RESOLUTION
            })
    }

    fn position_at(&self, value: f32) -> Option<Duration> {
        let duration = self.duration()?;
        let fraction = (value / PROGRESS_RESOLUTION).clamp(0.0, 1.0);
        Some(Duration::from_secs_f32(
            (duration.as_secs_f32() * fraction).round(),
        ))
    }
}

pub(super) fn drain<T>(events: &Receiver<T>) -> (Vec<T>, bool) {
    let mut received = Vec::new();
    loop {
        match events.try_recv() {
            Ok(event) => received.push(event),
            Err(TryRecvError::Empty) => return (received, true),
            Err(TryRecvError::Disconnected) => return (received, false),
        }
    }
}

fn random_seed() -> ShuffleSeed {
    ShuffleSeed(RandomState::new().hash_one(()))
}

pub(super) fn volume_at(value: f32) -> Option<Volume> {
    (0..=MAX_VOLUME_PERCENT)
        .find(|percent| f32::from(*percent) >= value.round())
        .and_then(|percent| Volume::try_from(percent).ok())
}

#[cfg(test)]
pub(super) mod tests {
    use gpui_kit as gpui;

    use super::view::BAR_ID;
    use gpui_kit::test::{TestEventExt, TestWindowExt};
    use gpui_kit::{Entity, MouseButton, ScrollDelta, TestAppContext, point, px};

    use super::*;
    use crate::app_shell::Screen;
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::album_grid::{NOW_PLAYING_TOGGLE_ID, card_id};
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, click, open_first_album, open_first_album_from,
        top_of,
    };
    use crate::app_shell::title_bar::BREADCRUMB_ROOT_ID;

    const SLIDER_TRACK_ID: &str = "slider-bar-container";
    const ALBUMS_UNDER_THE_BAR: usize = 24;
    const EMPTY_SPOT_IN_THE_BAR: f32 = 30.0;
    const WHEEL_STEP: f32 = -100.0;
    pub(in crate::app_shell) const FIRST_TRACK: &str = "album-0-track-0";
    const HALFWAY: f32 = 0.5;
    const HALF_OF_THE_TRACK: Duration = Duration::from_secs(90);
    const AFTER_THE_SEEK: Duration = Duration::from_secs(91);

    pub(super) fn player_bar(
        opened: &OpenedAlbum,
        cx: &TestAppContext,
    ) -> Option<Entity<PlayerBar>> {
        cx.read(|cx| match &opened.shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser.player_bar.clone(),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    pub(in crate::app_shell) fn deliver(
        opened: &OpenedAlbum,
        cx: &mut TestAppContext,
        events: Vec<PlaybackEvent>,
    ) {
        for event in events {
            opened.connector.emit(event);
        }
        cx.executor().advance_clock(EVENT_POLL_INTERVAL);
        cx.run_until_parked();
    }

    pub(in crate::app_shell) fn start_first_track(
        cx: &mut TestAppContext,
    ) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        start_first_track_from(cx, Arc::new(FakeConnector::default()))
    }

    pub(in crate::app_shell) fn start_first_track_from(
        cx: &mut TestAppContext,
        connector: Arc<FakeConnector>,
    ) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        let opened = open_first_album_from(cx, connector)?;
        click(cx, opened.window, track_id(0))?;
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::TrackStarted(TrackId::try_from(FIRST_TRACK).ok()?),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        let bar = player_bar(&opened, cx)?;
        Some((opened, bar))
    }

    fn position(bar: &Entity<PlayerBar>, cx: &TestAppContext) -> Duration {
        cx.read(|cx| bar.read(cx).position)
    }

    pub(in crate::app_shell) fn last_command(opened: &OpenedAlbum) -> Option<Command> {
        opened.connector.player.commands().pop()
    }

    #[gpui::test]
    fn dragging_the_progress_bar_seeks_there_and_progress_continues_from_it(
        cx: &mut TestAppContext,
    ) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, bar)) = started else { return };

        let dragged = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            let track = window.within(PROGRESS_ID).find(SLIDER_TRACK_ID).bounds();
            let target = point(track.left() + track.size.width * HALFWAY, track.center().y);
            window.pointer_down(target, MouseButton::Left, cx);
            window.pointer_up(target, MouseButton::Left, cx);
        });
        assert!(dragged.is_ok(), "the progress bar can be dragged");
        cx.run_until_parked();

        assert_eq!(
            last_command(&opened),
            Some(Command::Seek(HALF_OF_THE_TRACK))
        );
        assert_eq!(position(&bar, cx), HALF_OF_THE_TRACK);

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::Progress {
                position: AFTER_THE_SEEK,
            }],
        );

        assert_eq!(position(&bar, cx), AFTER_THE_SEEK);
    }

    #[gpui::test]
    fn the_play_button_pauses_and_resumes_with_the_engine_state(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        assert!(click(cx, opened.window, TOGGLE_ID).is_some());
        assert_eq!(last_command(&opened), Some(Command::Pause));

        deliver(
            &opened,
            cx,
            vec![PlaybackEvent::StateChanged(PlaybackState::Paused)],
        );
        assert!(click(cx, opened.window, TOGGLE_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::Resume));
    }

    #[gpui::test]
    fn previous_and_next_send_their_commands(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        assert!(click(cx, opened.window, NEXT_ID).is_some());
        assert_eq!(last_command(&opened), Some(Command::Next));
        assert!(click(cx, opened.window, PREVIOUS_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::Previous));
    }

    #[gpui::test]
    fn shuffle_toggles_on_and_off(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        assert!(click(cx, opened.window, SHUFFLE_ID).is_some());
        assert!(matches!(
            last_command(&opened),
            Some(Command::EnableShuffle(_))
        ));
        assert!(click(cx, opened.window, SHUFFLE_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::DisableShuffle));
    }

    #[gpui::test]
    fn repeat_cycles_through_all_one_and_off(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };

        let mut sent = Vec::new();
        for _ in 0..3 {
            assert!(click(cx, opened.window, REPEAT_ID).is_some());
            sent.extend(last_command(&opened));
        }

        assert_eq!(
            sent,
            [RepeatMode::All, RepeatMode::One, RepeatMode::Off].map(Command::SetRepeat)
        );
    }

    #[gpui::test]
    fn the_playing_albums_card_toggles_playback(cx: &mut TestAppContext) {
        let started = start_first_track(cx);
        assert!(started.is_some(), "the first track starts");
        let Some((opened, _bar)) = started else {
            return;
        };
        assert!(click(cx, opened.window, BREADCRUMB_ROOT_ID).is_some());

        assert!(click(cx, opened.window, NOW_PLAYING_TOGGLE_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::Pause));
        assert!(
            opened.album_page(cx).is_none(),
            "the toggle does not open the album"
        );
    }

    #[gpui::test]
    fn the_bar_is_hidden_until_a_track_starts(cx: &mut TestAppContext) {
        let opened = open_first_album(cx);
        assert!(opened.is_some(), "the album opens");
        let Some(opened) = opened else { return };
        let shown = |cx: &mut TestAppContext| {
            cx.update_window(opened.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(BAR_ID).is_some()
            })
            .unwrap_or(false)
        };

        assert!(!shown(cx));

        let started = TrackId::try_from(FIRST_TRACK).map(PlaybackEvent::TrackStarted);
        assert!(started.is_ok(), "the track id is valid");
        click(cx, opened.window, track_id(0));
        deliver(&opened, cx, started.into_iter().collect());

        assert!(shown(cx));
    }

    fn back_on_a_grid_under_the_bar(cx: &mut TestAppContext) -> Option<OpenedAlbum> {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::with_albums(
            ALBUMS_UNDER_THE_BAR,
        )));
        let (opened, _bar) = start_first_track_from(cx, connector)?;
        click(cx, opened.window, BREADCRUMB_ROOT_ID)?;
        Some(opened)
    }

    fn card_under_the_bar(opened: &OpenedAlbum, cx: &mut TestAppContext) -> Option<usize> {
        cx.update_window(opened.window, |_, window, _| {
            let bar = window.find(BAR_ID).bounds();
            (0..ALBUMS_UNDER_THE_BAR).find(|&index| {
                window
                    .try_find(card_id(index))
                    .is_some_and(|card| card.bounds().intersects(&bar))
            })
        })
        .ok()
        .flatten()
    }

    #[gpui::test]
    fn clicking_the_bar_does_not_open_the_album_beneath(cx: &mut TestAppContext) {
        let opened = back_on_a_grid_under_the_bar(cx);
        assert!(opened.is_some(), "the grid shows under a playing bar");
        let Some(opened) = opened else { return };
        assert!(
            card_under_the_bar(&opened, cx).is_some(),
            "a card lies under the bar"
        );

        let clicked = cx.update_window(opened.window, |_, window, cx| {
            let spot = point(px(EMPTY_SPOT_IN_THE_BAR), px(EMPTY_SPOT_IN_THE_BAR));
            window.click_at(BAR_ID, spot, cx);
        });
        cx.run_until_parked();

        assert!(clicked.is_ok());
        assert!(opened.album_page(cx).is_none());
    }

    #[gpui::test]
    fn the_wheel_over_the_bar_still_scrolls_the_grid(cx: &mut TestAppContext) {
        let opened = back_on_a_grid_under_the_bar(cx);
        assert!(opened.is_some(), "the grid shows under a playing bar");
        let Some(opened) = opened else { return };
        let before = top_of(cx, opened.window, card_id(0));

        let scrolled = cx.update_window(opened.window, |_, window, cx| {
            let step = ScrollDelta::Pixels(point(px(0.0), px(WHEEL_STEP)));
            window.scroll(BAR_ID, step, cx);
        });
        cx.run_until_parked();

        assert!(scrolled.is_ok());
        let after = top_of(cx, opened.window, card_id(0));
        assert!(after < before, "{before:?} then {after:?}");
    }
}
