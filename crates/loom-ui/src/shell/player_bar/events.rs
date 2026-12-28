use std::collections::HashSet;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::time::{Duration, SystemTime};

use loom_audio::Command;
use loom_domain::{PlaybackEvent, PlaybackState};
use rune::Tx;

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
                let change = shell.apply_player_events(owner, events, tx);
                if let Some(receiver) = receiver {
                    shell.poll_player(owner, receiver);
                }
                change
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

    fn apply_player_events(
        &mut self,
        owner: PageId,
        events: Vec<PlaybackEvent>,
        tx: &mut Tx,
    ) -> Change {
        let Some(browser) = self.browser_owned_mut(owner) else {
            return Change::Silent;
        };
        let previous = PlayerSnapshot::from_browser(browser);
        let previous_line = browser.player.as_ref().and_then(Player::shown_lyric_line);
        let (mut visible, transitions) = drain_into_player(browser, events);
        for transition in transitions {
            visible |= match transition {
                EventTransition::Health(health) => self.on_stream_health(owner, health),
                EventTransition::State(state) => self.maybe_announce_recovery(owner, state),
            };
        }
        visible |= self.sync_current_labels(owner, previous.current.as_ref());
        if self.sweeps_lyrics() {
            tx.request_poll();
        }
        let Some(browser) = self.browser_owned(owner) else {
            return if visible {
                Change::Visible
            } else {
                Change::Silent
            };
        };
        let after = browser.player.as_ref().and_then(Player::now_playing);
        let track_changed = browser
            .player
            .as_ref()
            .and_then(|player| player.now.clone())
            != previous.now;
        let line = browser.player.as_ref().and_then(Player::shown_lyric_line);
        if line != previous_line && !track_changed {
            tx.animated();
        }
        let now_playing_changed = previous.now_playing != after;
        let media_changed = browser.player.as_ref().map(Player::media_key) != previous.media;
        let cover = browser
            .player
            .as_ref()
            .and_then(Player::current)
            .and_then(|track| track.cover_art.clone());
        let cover_changed = cover != previous.cover;
        let sheet_open = browser
            .player
            .as_ref()
            .is_some_and(|player| player.sheet != Sheet::Closed);
        self.apply_cover_and_now_playing(
            owner,
            cover_changed,
            cover.clone(),
            now_playing_changed,
            after,
        );
        if sheet_open
            && let Some(cover) = cover
            && let Some(browser) = self.browser_owned_mut(owner)
        {
            browser.covers.request_colors(&cover);
        }
        if track_changed
            && self
                .browser_owned(owner)
                .and_then(|browser| browser.player.as_ref())
                .and_then(Player::current)
                .is_some()
        {
            self.load_lyrics(owner, tx);
        }
        if media_changed {
            self.media_changed();
        }
        if visible {
            Change::Visible
        } else {
            Change::Silent
        }
    }

    fn sync_current_labels(
        &mut self,
        owner: PageId,
        previous: Option<&loom_domain::TrackId>,
    ) -> bool {
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return false;
        };
        let after = player.current().map(|track| track.id.clone());
        if after.as_ref() == previous {
            return false;
        }
        player.sync_display();
        true
    }

    fn apply_cover_and_now_playing(
        &mut self,
        owner: PageId,
        cover_changed: bool,
        cover: Option<loom_domain::CoverArtId>,
        now_playing_changed: bool,
        after: Option<(loom_domain::TrackId, PlaybackState)>,
    ) {
        if !cover_changed && !now_playing_changed {
            return;
        }
        let Some(browser) = self.browser_owned_mut(owner) else {
            return;
        };
        if cover_changed {
            match cover {
                Some(cover) => browser.covers.show(COVER_AREA, HashSet::from([cover])),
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
            browser.extras.folder_view.set_now_playing(after);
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
                self.start_hearing(&track);
                self.now = Some(track);
                self.requested = None;
                self.requested_position = Duration::ZERO;
                let moved_line = self.show_position(Duration::ZERO);
                self.remaining.set(self.remaining_label());
                self.offer_resume();
                changed || moved_line || (had_offer && self.bookmarks.offer.is_none())
            }
            PlaybackEvent::StateChanged(state) => {
                let changed = self.state != state;
                self.state = state;
                if matches!(state, PlaybackState::Paused | PlaybackState::Stopped) {
                    self.bookmark_position();
                }
                if state == PlaybackState::Stopped {
                    self.stop_hearing();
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
            PlaybackEvent::StreamHealthChanged(_) => false,
            PlaybackEvent::Progress { position } => {
                self.count_listened(position, scrobbles);
                self.hear(position);
                self.show_position(position)
            }
            PlaybackEvent::TrackFailed { track, reason } => {
                tracing::warn!(%track, ?reason, "a track could not be played");
                self.note_failure(&track);
                false
            }
            PlaybackEvent::QueueChanged {
                current,
                played,
                upcoming,
            } => {
                let changed =
                    self.requested != current || self.played != played || self.upcoming != upcoming;
                self.follow_queue(current.as_ref());
                if self.requested != current {
                    self.requested_position = Duration::ZERO;
                }
                self.requested = current;
                self.queue_changed();
                self.played = played;
                self.upcoming = upcoming;
                self.queue_revision = self.queue_revision.wrapping_add(1);
                changed
            }
            PlaybackEvent::QueueFinished => {
                self.leave_bookmarked_track();
                self.stop_hearing();
                let changed = self.now.take().is_some()
                    || !self.played.is_empty()
                    || !self.upcoming.is_empty();
                self.requested = None;
                self.requested_position = Duration::ZERO;
                self.stream_status.clear();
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

struct PlayerSnapshot {
    now: Option<loom_domain::TrackId>,
    current: Option<loom_domain::TrackId>,
    cover: Option<loom_domain::CoverArtId>,
    now_playing: Option<(loom_domain::TrackId, PlaybackState)>,
    media: Option<(Option<loom_domain::TrackId>, PlaybackState)>,
}

impl PlayerSnapshot {
    fn from_browser(browser: &Browser) -> Self {
        let player = browser.player.as_ref();
        Self {
            now: player.and_then(|player| player.now.clone()),
            current: player
                .and_then(Player::current)
                .map(|track| track.id.clone()),
            cover: player
                .and_then(Player::current)
                .and_then(|track| track.cover_art.clone()),
            now_playing: player.and_then(Player::now_playing),
            media: player.map(Player::media_key),
        }
    }
}

enum EventTransition {
    Health(loom_domain::StreamHealth),
    State(PlaybackState),
}

fn drain_into_player(
    browser: &mut Browser,
    events: Vec<PlaybackEvent>,
) -> (bool, Vec<EventTransition>) {
    let mut visible = false;
    let mut transitions = Vec::new();
    let Browser {
        player, scrobbles, ..
    } = browser;
    if let Some(player) = player.as_mut() {
        for event in events {
            match event {
                PlaybackEvent::StreamHealthChanged(health) => {
                    transitions.push(EventTransition::Health(health));
                }
                PlaybackEvent::StateChanged(state) => {
                    visible |= player.receive(PlaybackEvent::StateChanged(state), scrobbles);
                    transitions.push(EventTransition::State(state));
                }
                other => {
                    visible |= player.receive(other, scrobbles);
                }
            }
        }
        player.sync_queue();
    }
    (visible, transitions)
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
