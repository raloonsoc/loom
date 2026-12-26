use std::sync::mpsc::{SyncSender, TrySendError};

use loom_domain::PlaybackEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Backpressure {
    WaitForRoom,
    DropWhenFull,
}

impl Backpressure {
    fn of(event: &PlaybackEvent) -> Self {
        match event {
            PlaybackEvent::Progress { .. } => Self::DropWhenFull,
            PlaybackEvent::StateChanged(_)
            | PlaybackEvent::StreamHealthChanged(_)
            | PlaybackEvent::TrackStarted(_)
            | PlaybackEvent::StreamFormat { .. }
            | PlaybackEvent::TrackFailed { .. }
            | PlaybackEvent::QueueChanged { .. }
            | PlaybackEvent::QueueFinished => Self::WaitForRoom,
        }
    }
}

pub(super) struct Events {
    sender: SyncSender<PlaybackEvent>,
}

impl Events {
    pub(super) fn new(sender: SyncSender<PlaybackEvent>) -> Self {
        Self { sender }
    }

    pub(super) fn publish(&self, event: PlaybackEvent) {
        match Backpressure::of(&event) {
            Backpressure::WaitForRoom => {
                if self.sender.send(event).is_err() {
                    tracing::debug!("no playback observer left, dropping the event");
                }
            }
            Backpressure::DropWhenFull => match self.sender.try_send(event) {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    tracing::trace!("playback observer is behind, dropping a progress update");
                }
                Err(TrySendError::Disconnected(_)) => {
                    tracing::debug!("no playback observer left, dropping the event");
                }
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{sync::mpsc, time::Duration};

    use loom_domain::{PlaybackEvent, PlaybackState};

    use super::Events;

    #[test]
    fn drops_progress_when_the_observer_is_behind_but_keeps_earlier_events() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let events = Events::new(sender);

        events.publish(PlaybackEvent::StateChanged(PlaybackState::Playing));
        events.publish(PlaybackEvent::Progress {
            position: Duration::ZERO,
        });

        assert_eq!(
            receiver.try_iter().collect::<Vec<_>>(),
            [PlaybackEvent::StateChanged(PlaybackState::Playing)]
        );
    }

    #[test]
    fn keeps_publishing_after_the_observer_is_gone() {
        let (sender, receiver) = mpsc::sync_channel(1);
        let events = Events::new(sender);
        drop(receiver);

        events.publish(PlaybackEvent::QueueFinished);
        events.publish(PlaybackEvent::Progress {
            position: Duration::ZERO,
        });
    }
}
