use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::PlaybackEvent;

use super::{COVER_AREA, PlayedStream, Player, Sheet, Shell};
use crate::background::Change;
use crate::shell::PageId;
use crate::shell::library::Browser;

pub(in crate::shell) const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(16);
const EVENTS_TASK: &str = "loom-playback-events";

impl Shell {
    pub(in crate::shell) fn start_player_listener(&mut self, owner: PageId) {
        let output = self.output_device.clone();
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return;
        };
        let Some(receiver) = player.receiver.take() else {
            return;
        };
        if let Some(output) = output {
            player.send(Command::SetOutputDevice(Some(output)));
        }
        self.poll_player(owner, receiver);
    }

    fn poll_player(&mut self, owner: PageId, receiver: Receiver<PlaybackEvent>) {
        let task = self.background.run_after(
            EVENTS_TASK,
            EVENT_POLL_INTERVAL,
            move || {
                let (events, open) = drain(&receiver);
                (events, open.then_some(receiver))
            },
            move |shell, (events, receiver), tx| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                let Browser {
                    covers,
                    player,
                    album,
                    artist,
                    playlist,
                    ..
                } = browser;
                let Some(player) = player.as_mut() else {
                    return Change::Silent;
                };
                let previous_track = player.now.clone();
                let before = player.now_playing();
                let now = tx.wall_time();
                let mut visible = false;
                for event in events {
                    visible |= player.receive(event, now);
                }
                let after = player.now_playing();
                let track_changed = player.now != previous_track;
                let cover = player.current().and_then(|track| track.cover_art.clone());
                let sheet_open = player.sheet != Sheet::Closed;
                if track_changed {
                    match cover.clone() {
                        Some(cover) => {
                            covers.show(COVER_AREA, HashSet::from([cover]));
                        }
                        None => covers.hide(COVER_AREA),
                    }
                }
                if before != after {
                    if let Some(page) = album.as_mut() {
                        page.set_now_playing(after.clone());
                    }
                    if let Some(page) = artist.as_mut() {
                        page.set_now_playing(after.clone());
                    }
                    if let Some(page) = playlist.as_mut() {
                        page.set_now_playing(after.clone());
                    }
                }
                if sheet_open && let Some(cover) = cover {
                    covers.colors(&cover);
                }
                if track_changed && player.current().is_some() {
                    shell.load_lyrics(owner, tx);
                }
                if let Some(receiver) = receiver {
                    shell.poll_player(owner, receiver);
                }
                if visible {
                    Change::Visible
                } else {
                    Change::Silent
                }
            },
        );
        match task {
            Ok(task) => {
                if let Some(player) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.player.as_mut())
                {
                    player.listener = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not schedule playback events"),
        }
    }
}

impl Player {
    fn receive(&mut self, event: PlaybackEvent, now: SystemTime) -> bool {
        match event {
            PlaybackEvent::TrackStarted(track) => {
                let changed = self.now.as_ref() != Some(&track);
                self.now = Some(track);
                if changed {
                    self.hovered_artist = None;
                }
                self.show_position(Duration::ZERO);
                self.remaining.set(self.remaining_label());
                changed
            }
            PlaybackEvent::StateChanged(state) => {
                let changed = self.state != state;
                self.state = state;
                changed
            }
            PlaybackEvent::StreamFormat { track, format } => {
                let stream = PlayedStream {
                    track,
                    format,
                    quality: self.stream_quality,
                };
                let changed = self.stream_format.as_ref() != Some(&stream);
                self.stream_format = Some(stream);
                changed
            }
            PlaybackEvent::Progress { position } => self.show_position(position),
            PlaybackEvent::TrackFailed { track, reason } => {
                tracing::warn!(%track, ?reason, "a track could not be played");
                false
            }
            PlaybackEvent::QueueChanged { played, upcoming } => {
                let changed = self.played != played || self.upcoming != upcoming;
                self.played = played;
                self.upcoming = upcoming;
                changed
            }
            PlaybackEvent::QueueFinished => {
                let changed = self.now.take().is_some()
                    || !self.played.is_empty()
                    || !self.upcoming.is_empty();
                self.played.clear();
                self.upcoming.clear();
                let was_open = self.sheet != Sheet::Closed;
                self.set_sheet(Sheet::Closed, now);
                changed || was_open
            }
        }
    }
}

fn drain(receiver: &Receiver<PlaybackEvent>) -> (Vec<PlaybackEvent>, bool) {
    let mut events = Vec::new();
    let mut progress = None;
    let open = loop {
        match receiver.try_recv() {
            Ok(event @ PlaybackEvent::Progress { .. }) => progress = Some(event),
            Ok(event) => {
                if matches!(
                    event,
                    PlaybackEvent::TrackStarted(_) | PlaybackEvent::QueueFinished
                ) {
                    events.extend(progress.take());
                }
                events.push(event);
            }
            Err(TryRecvError::Empty) => break true,
            Err(TryRecvError::Disconnected) => break false,
        }
    };
    events.extend(progress);
    (events, open)
}
