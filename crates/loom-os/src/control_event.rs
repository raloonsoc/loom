use std::time::Duration;

use loom_domain::{MediaControlRequest, SeekDirection, SeekOffset, Volume};
use souvlaki::{MediaControlEvent, MediaPosition};

pub const SEEK_STEP: Duration = Duration::from_secs(10);
const MAX_VOLUME_PERCENT: u8 = 100;

pub(crate) fn request_for(event: MediaControlEvent) -> Option<MediaControlRequest> {
    let request = match event {
        MediaControlEvent::Play => MediaControlRequest::Play,
        MediaControlEvent::Pause => MediaControlRequest::Pause,
        MediaControlEvent::Toggle => MediaControlRequest::Toggle,
        MediaControlEvent::Stop => MediaControlRequest::Stop,
        MediaControlEvent::Next => MediaControlRequest::Next,
        MediaControlEvent::Previous => MediaControlRequest::Previous,
        MediaControlEvent::Seek(direction) => seek_by(direction, SEEK_STEP),
        MediaControlEvent::SeekBy(direction, amount) => seek_by(direction, amount),
        MediaControlEvent::SetPosition(MediaPosition(position)) => {
            MediaControlRequest::SeekTo(position)
        }
        MediaControlEvent::SetVolume(level) => MediaControlRequest::SetVolume(volume_at(level)?),
        ignored => {
            tracing::debug!(event = ?ignored, "ignored a media control event");
            return None;
        }
    };
    Some(request)
}

fn seek_by(direction: souvlaki::SeekDirection, amount: Duration) -> MediaControlRequest {
    let direction = match direction {
        souvlaki::SeekDirection::Forward => SeekDirection::Forward,
        souvlaki::SeekDirection::Backward => SeekDirection::Backward,
    };
    MediaControlRequest::SeekBy(SeekOffset { direction, amount })
}

fn volume_at(level: f64) -> Option<Volume> {
    let percent = (level.clamp(0.0, 1.0) * f64::from(MAX_VOLUME_PERCENT)).round();
    (0..=MAX_VOLUME_PERCENT)
        .find(|candidate| f64::from(*candidate) >= percent)
        .and_then(|candidate| Volume::try_from(candidate).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEVEN_SECONDS: Duration = Duration::from_secs(7);
    const HALF: f64 = 0.5;
    const TOO_LOUD: f64 = 1.7;

    #[test]
    fn maps_transport_buttons_to_requests() {
        assert_eq!(
            request_for(MediaControlEvent::Toggle),
            Some(MediaControlRequest::Toggle)
        );
        assert_eq!(
            request_for(MediaControlEvent::Next),
            Some(MediaControlRequest::Next)
        );
        assert_eq!(
            request_for(MediaControlEvent::Previous),
            Some(MediaControlRequest::Previous)
        );
    }

    #[test]
    fn a_seek_without_an_amount_uses_the_default_step() {
        assert_eq!(
            request_for(MediaControlEvent::Seek(souvlaki::SeekDirection::Backward)),
            Some(MediaControlRequest::SeekBy(SeekOffset {
                direction: SeekDirection::Backward,
                amount: SEEK_STEP,
            }))
        );
    }

    #[test]
    fn keeps_the_amount_of_a_seek_by_offset() {
        assert_eq!(
            request_for(MediaControlEvent::SeekBy(
                souvlaki::SeekDirection::Forward,
                SEVEN_SECONDS
            )),
            Some(MediaControlRequest::SeekBy(SeekOffset {
                direction: SeekDirection::Forward,
                amount: SEVEN_SECONDS,
            }))
        );
    }

    #[test]
    fn maps_a_position_change_to_an_absolute_seek() {
        assert_eq!(
            request_for(MediaControlEvent::SetPosition(MediaPosition(SEVEN_SECONDS))),
            Some(MediaControlRequest::SeekTo(SEVEN_SECONDS))
        );
    }

    #[test]
    fn maps_and_clamps_the_volume_level() {
        assert_eq!(
            request_for(MediaControlEvent::SetVolume(HALF)),
            Volume::try_from(50)
                .ok()
                .map(MediaControlRequest::SetVolume)
        );
        assert_eq!(
            request_for(MediaControlEvent::SetVolume(TOO_LOUD)),
            Some(MediaControlRequest::SetVolume(Volume::FULL))
        );
    }

    #[test]
    fn ignores_requests_loom_does_not_support() {
        assert_eq!(request_for(MediaControlEvent::Raise), None);
        assert_eq!(request_for(MediaControlEvent::Quit), None);
    }
}
