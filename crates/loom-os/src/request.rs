use std::sync::mpsc::{self, Receiver, SyncSender, TrySendError};

use loom_domain::MediaControlRequest;

pub const REQUEST_CAPACITY: usize = 16;

#[derive(Debug, Clone)]
pub struct RequestSender(SyncSender<MediaControlRequest>);

impl RequestSender {
    pub fn deliver(&self, request: MediaControlRequest) {
        match self.0.try_send(request) {
            Ok(()) => {}
            Err(TrySendError::Full(dropped)) => {
                tracing::warn!(request = ?dropped, "dropped a media control request because the queue is full");
            }
            Err(TrySendError::Disconnected(dropped)) => {
                tracing::debug!(request = ?dropped, "dropped a media control request after the player closed");
            }
        }
    }
}

#[must_use]
pub fn request_channel() -> (RequestSender, Receiver<MediaControlRequest>) {
    let (sender, receiver) = mpsc::sync_channel(REQUEST_CAPACITY);
    (RequestSender(sender), receiver)
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::sync::{Arc, Mutex};
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::test_support::{WarningSubscriber, recorded_warnings};

    const DELIVERY_DEADLINE: Duration = Duration::from_secs(5);

    #[test]
    fn delivers_requests_in_order() {
        let (sender, receiver) = request_channel();

        sender.deliver(MediaControlRequest::Pause);
        sender.deliver(MediaControlRequest::Next);

        assert_eq!(
            receiver.try_iter().collect::<Vec<_>>(),
            [MediaControlRequest::Pause, MediaControlRequest::Next]
        );
    }

    #[test]
    fn a_request_sent_to_a_full_queue_is_dropped_with_a_warning_instead_of_blocking() {
        let (sender, receiver) = request_channel();
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let subscriber = WarningSubscriber::new(Arc::clone(&warnings));
        let (finished, delivered) = mpsc::channel();

        thread::spawn(move || {
            tracing::subscriber::with_default(subscriber, || {
                for _ in 0..=REQUEST_CAPACITY {
                    sender.deliver(MediaControlRequest::Toggle);
                }
            });
            finished.send(()).ok();
        });

        assert_eq!(delivered.recv_timeout(DELIVERY_DEADLINE), Ok(()));
        assert_eq!(receiver.try_iter().count(), REQUEST_CAPACITY);
        assert_eq!(recorded_warnings(&warnings).len(), 1);
    }

    #[test]
    fn delivering_after_the_player_closed_does_not_block_or_warn() {
        let (sender, receiver) = request_channel();
        drop(receiver);
        let warnings = Arc::new(Mutex::new(Vec::new()));
        let subscriber = WarningSubscriber::new(Arc::clone(&warnings));

        tracing::subscriber::with_default(subscriber, || {
            sender.deliver(MediaControlRequest::Play);
        });

        assert_eq!(recorded_warnings(&warnings), Vec::<String>::new());
    }
}
