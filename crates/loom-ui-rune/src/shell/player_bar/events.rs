use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState};

use super::{COVER_AREA, PlayedStream, Player, Sheet, Shell};
use crate::background::Change;
use crate::shell::PageId;
use crate::shell::library::Browser;
use crate::shell::scrobble_sync::ScrobbleSync;

pub(in crate::shell) const EVENT_POLL_INTERVAL: Duration = Duration::from_millis(16);
pub(crate) const EVENTS_TASK: &str = "loom-playback-events";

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
        let mut receiver = Some(receiver);
        let task = self.background.run_after_when(
            EVENTS_TASK,
            EVENT_POLL_INTERVAL,
            move || {
                let (events, open) = drain(receiver.as_ref()?);
                if events.is_empty() && open {
                    return None;
                }
                let receiver = open.then(|| receiver.take()).flatten();
                Some((events, receiver))
            },
            move |shell, (events, receiver), tx| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                let previous_track = browser
                    .player
                    .as_ref()
                    .and_then(|player| player.now.clone());
                let before = browser.player.as_ref().and_then(Player::now_playing);
                let media_before = browser.player.as_ref().map(Player::media_key);
                let mut visible = false;
                {
                    let Browser {
                        player, scrobbles, ..
                    } = browser;
                    if let Some(player) = player.as_mut() {
                        for event in events {
                            visible |= player.receive(event, scrobbles);
                        }
                        player.sync_queue();
                    }
                }
                let after = browser.player.as_ref().and_then(Player::now_playing);
                let track_changed = browser
                    .player
                    .as_ref()
                    .and_then(|player| player.now.clone())
                    != previous_track;
                let now_playing_changed = before != after;
                let media_changed = browser.player.as_ref().map(Player::media_key) != media_before;
                let cover = browser
                    .player
                    .as_ref()
                    .and_then(Player::current)
                    .and_then(|track| track.cover_art.clone());
                let sheet_open = browser
                    .player
                    .as_ref()
                    .is_some_and(|player| player.sheet != Sheet::Closed);
                if (track_changed || now_playing_changed)
                    && let Some(browser) = shell.browser_owned_mut(owner)
                {
                    if track_changed {
                        match cover.clone() {
                            Some(cover) => {
                                browser.covers.show(COVER_AREA, HashSet::from([cover]));
                            }
                            None => browser.covers.hide(COVER_AREA),
                        }
                    }
                    if now_playing_changed {
                        if let Some(page) = browser.album.as_mut() {
                            page.set_now_playing(after.clone());
                        }
                        if let Some(page) = browser.artist.as_mut() {
                            page.set_now_playing(after.clone());
                        }
                        if let Some(page) = browser.playlist.as_mut() {
                            page.set_now_playing(after.clone());
                        }
                        browser.favorites.set_now_playing(after.clone());
                        browser.extras.folder_view.set_now_playing(after.clone());
                    }
                }
                if sheet_open
                    && let Some(cover) = cover.clone()
                    && let Some(browser) = shell.browser_owned_mut(owner)
                {
                    browser.covers.request_colors(&cover);
                }
                if track_changed
                    && shell
                        .browser_owned(owner)
                        .and_then(|browser| browser.player.as_ref())
                        .and_then(Player::current)
                        .is_some()
                {
                    shell.load_lyrics(owner, tx);
                }
                if media_changed {
                    shell.media_changed();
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
    fn receive(&mut self, event: PlaybackEvent, scrobbles: &ScrobbleSync) -> bool {
        match event {
            PlaybackEvent::TrackStarted(track) => {
                let changed = self.now.as_ref() != Some(&track);
                let had_offer = self.bookmarks.offer.is_some();
                self.leave_bookmarked_track();
                self.begin_listening(&track, scrobbles);
                self.now = Some(track);
                self.show_position(Duration::ZERO);
                self.remaining.set(self.remaining_label());
                self.offer_resume();
                changed || (had_offer && self.bookmarks.offer.is_none())
            }
            PlaybackEvent::StateChanged(state) => {
                let changed = self.state != state;
                self.state = state;
                if matches!(state, PlaybackState::Paused | PlaybackState::Stopped) {
                    self.bookmark_position();
                }
                self.queue_changed();
                self.announce(scrobbles);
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
            PlaybackEvent::Progress { position } => {
                self.count_listened(position, scrobbles);
                self.show_position(position)
            }
            PlaybackEvent::TrackFailed { track, reason } => {
                tracing::warn!(%track, ?reason, "a track could not be played");
                false
            }
            PlaybackEvent::QueueChanged { played, upcoming } => {
                let changed = self.played != played || self.upcoming != upcoming;
                self.queue_changed();
                self.played = played;
                self.upcoming = upcoming;
                self.queue_revision = self.queue_revision.wrapping_add(1);
                changed
            }
            PlaybackEvent::QueueFinished => {
                self.leave_bookmarked_track();
                let changed = self.now.take().is_some()
                    || !self.played.is_empty()
                    || !self.upcoming.is_empty();
                self.played.clear();
                self.upcoming.clear();
                self.queue_revision = self.queue_revision.wrapping_add(1);
                let was_open = self.sheet != Sheet::Closed;
                self.set_sheet(Sheet::Closed, SystemTime::UNIX_EPOCH);
                changed || was_open
            }
        }
    }
}

fn drain(receiver: &Receiver<PlaybackEvent>) -> (Vec<PlaybackEvent>, bool) {
    let mut events = Vec::new();
    let open = loop {
        match receiver.try_recv() {
            Ok(event) => events.push(event),
            Err(TryRecvError::Empty) => break true,
            Err(TryRecvError::Disconnected) => break false,
        }
    };
    (events, open)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::time::Duration;

    use loom_domain::{PlaybackEvent, PlaybackState};

    use super::drain;

    #[test]
    fn every_progress_event_keeps_its_order() {
        let (sender, receiver) = mpsc::channel();
        let expected = vec![
            PlaybackEvent::Progress {
                position: Duration::from_secs(1),
            },
            PlaybackEvent::Progress {
                position: Duration::from_secs(2),
            },
            PlaybackEvent::StateChanged(PlaybackState::Paused),
            PlaybackEvent::Progress {
                position: Duration::from_secs(3),
            },
        ];
        for event in &expected {
            assert!(sender.send(event.clone()).is_ok());
        }
        let (events, open) = drain(&receiver);
        assert!(open);
        assert_eq!(events, expected);
    }

    #[test]
    fn progress_is_flushed_before_the_next_event() {
        let (sender, receiver) = mpsc::channel();
        let progress = PlaybackEvent::Progress {
            position: Duration::from_secs(12),
        };
        let state = PlaybackEvent::StateChanged(PlaybackState::Paused);
        assert!(sender.send(progress.clone()).is_ok());
        assert!(sender.send(state.clone()).is_ok());
        let (events, open) = drain(&receiver);
        assert!(open);
        assert_eq!(events, [progress, state]);
    }
}
