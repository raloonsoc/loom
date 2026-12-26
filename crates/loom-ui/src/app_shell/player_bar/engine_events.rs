use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::Duration;

use gpui_kit::component::slider::SliderEvent;
use gpui_kit::{Context, Task, Window};
use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState};

use super::{
    EVENT_POLL_INTERVAL, NowPlayingChanged, PROGRESS_RESOLUTION, PlayedStream, PlayerBar, Sheet,
};

impl PlayerBar {
    pub(super) fn listen(
        events: Receiver<PlaybackEvent>,
        window: &Window,
        cx: &Context<Self>,
    ) -> Task<()> {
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
    pub(super) fn receive(
        &mut self,
        event: PlaybackEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            PlaybackEvent::TrackStarted(track) => {
                self.leave_bookmarked_track(cx);
                self.begin_listening(&track, cx);
                self.now = Some(track);
                self.requested = None;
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
            PlaybackEvent::StreamHealthChanged(health) => {
                self.on_stream_health(health, cx);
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
                self.requested = None;
                self.stream_status.clear();
                self.played.clear();
                self.upcoming.clear();
                self.set_sheet(Sheet::Closed, cx);
            }
        }
    }
    pub(super) fn show_position(
        &mut self,
        position: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.position = position;
        self.follow_lyrics(cx);
        if self.seeking {
            return;
        }
        let value = self.progress_value(position);
        self.progress
            .update(cx, |slider, cx| slider.set_value(value, window, cx));
    }
    pub(super) fn on_progress_slider(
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
    pub(super) fn seek_to(
        &mut self,
        target: Duration,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.send(Command::Seek(target));
        self.show_position(target, window, cx);
        self.media_changed(cx);
        cx.notify();
    }
    pub(super) fn progress_value(&self, position: Duration) -> f32 {
        self.duration()
            .filter(|duration| !duration.is_zero())
            .map_or(0.0, |duration| {
                (position.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
                    * PROGRESS_RESOLUTION
            })
    }
    pub(super) fn position_at(&self, value: f32) -> Option<Duration> {
        let duration = self.duration()?;
        let fraction = (value / PROGRESS_RESOLUTION).clamp(0.0, 1.0);
        Some(Duration::from_secs_f32(
            (duration.as_secs_f32() * fraction).round(),
        ))
    }
}

pub(in crate::app_shell) fn drain<T>(events: &Receiver<T>) -> (Vec<T>, bool) {
    let mut received = Vec::new();
    loop {
        match events.try_recv() {
            Ok(event) => received.push(event),
            Err(TryRecvError::Empty) => return (received, true),
            Err(TryRecvError::Disconnected) => return (received, false),
        }
    }
}
