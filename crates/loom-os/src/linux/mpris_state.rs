use std::time::{Duration, Instant};

use loom_domain::{MediaControlRequest, PlaybackState, SeekDirection, SeekOffset};

use crate::Track;

pub(super) const SEEK_TOLERANCE: Duration = Duration::from_secs(1);
const TRACK_PATH_PREFIX: &str = "/org/loom/track/";
pub(super) const NO_TRACK_PATH: &str = "/org/mpris/MediaPlayer2/TrackList/NoTrack";
const PLAYING: &str = "Playing";
const PAUSED: &str = "Paused";
const STOPPED: &str = "Stopped";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Continuity {
    Continuous,
    Jumped,
}

#[derive(Debug)]
pub(super) struct MprisState {
    track: Option<Track>,
    generation: u64,
    awaiting_first_position: bool,
    state: PlaybackState,
    anchor: Duration,
    anchored_at: Instant,
}

impl MprisState {
    pub(super) fn new(now: Instant) -> Self {
        Self {
            track: None,
            generation: 0,
            awaiting_first_position: true,
            state: PlaybackState::Stopped,
            anchor: Duration::ZERO,
            anchored_at: now,
        }
    }

    pub(super) fn set_track(&mut self, track: Track, now: Instant) {
        self.track = Some(track);
        self.generation += 1;
        self.awaiting_first_position = true;
        self.anchor = Duration::ZERO;
        self.anchored_at = now;
    }

    pub(super) fn clear(&mut self, now: Instant) {
        self.track = None;
        self.awaiting_first_position = true;
        self.state = PlaybackState::Stopped;
        self.anchor = Duration::ZERO;
        self.anchored_at = now;
    }

    pub(super) fn set_playback(
        &mut self,
        state: PlaybackState,
        position: Duration,
        now: Instant,
    ) -> Continuity {
        let expected = self.position(now);
        let continuity = if self.awaiting_first_position
            || self.track.is_none()
            || position.abs_diff(expected) <= SEEK_TOLERANCE
        {
            Continuity::Continuous
        } else {
            Continuity::Jumped
        };
        self.awaiting_first_position = false;
        self.state = state;
        self.anchor = position;
        self.anchored_at = now;
        continuity
    }

    pub(super) fn position(&self, now: Instant) -> Duration {
        let elapsed = match self.state {
            PlaybackState::Playing => now.saturating_duration_since(self.anchored_at),
            PlaybackState::Loading | PlaybackState::Paused | PlaybackState::Stopped => {
                Duration::ZERO
            }
        };
        let position = self.anchor.saturating_add(elapsed);
        self.duration()
            .map_or(position, |duration| position.min(duration))
    }

    pub(super) fn track(&self) -> Option<&Track> {
        self.track.as_ref()
    }

    pub(super) fn duration(&self) -> Option<Duration> {
        self.track.as_ref().and_then(|track| track.duration)
    }

    pub(super) fn track_id(&self) -> String {
        match self.track {
            Some(_) => format!("{TRACK_PATH_PREFIX}{}", self.generation),
            None => NO_TRACK_PATH.to_owned(),
        }
    }

    pub(super) fn status(&self) -> &'static str {
        match self.state {
            PlaybackState::Playing | PlaybackState::Loading => PLAYING,
            PlaybackState::Paused => PAUSED,
            PlaybackState::Stopped => STOPPED,
        }
    }

    pub(super) fn position_request(
        &self,
        track_id: &str,
        position_micros: i64,
    ) -> Option<MediaControlRequest> {
        if self.track.is_none() || track_id != self.track_id() {
            return None;
        }
        let position = Duration::from_micros(u64::try_from(position_micros).ok()?);
        if self.duration().is_some_and(|duration| position > duration) {
            return None;
        }
        Some(MediaControlRequest::SeekTo(position))
    }
}

pub(super) fn seek_request(offset_micros: i64) -> Option<MediaControlRequest> {
    let direction = match offset_micros.signum() {
        1 => SeekDirection::Forward,
        -1 => SeekDirection::Backward,
        _ => return None,
    };
    Some(MediaControlRequest::SeekBy(SeekOffset {
        direction,
        amount: Duration::from_micros(offset_micros.unsigned_abs()),
    }))
}

pub(super) fn micros(duration: Duration) -> i64 {
    i64::try_from(duration.as_micros()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    const TRACK_LENGTH: Duration = Duration::from_secs(180);
    const START: Duration = Duration::from_secs(30);
    const FIVE_SECONDS: Duration = Duration::from_secs(5);
    const LATE: Duration = Duration::from_secs(500);
    const JUMP_TARGET: Duration = Duration::from_secs(90);
    const TEN_SECONDS_MICROS: i64 = 10_000_000;

    fn track() -> Track {
        Track {
            title: "Song".to_owned(),
            artist: None,
            album: None,
            duration: Some(TRACK_LENGTH),
            artwork: None,
        }
    }

    fn playing_from_start(now: Instant) -> MprisState {
        let mut state = MprisState::new(now);
        state.set_track(track(), now);
        state.set_playback(PlaybackState::Playing, START, now);
        state
    }

    #[test]
    fn extrapolates_the_position_while_playing() {
        let now = Instant::now();
        let state = playing_from_start(now);

        assert_eq!(state.position(now + FIVE_SECONDS), START + FIVE_SECONDS);
    }

    #[test]
    fn freezes_the_position_while_paused() {
        let now = Instant::now();
        let mut state = playing_from_start(now);

        state.set_playback(PlaybackState::Paused, START, now);

        assert_eq!(state.position(now + FIVE_SECONDS), START);
    }

    #[test]
    fn never_reports_a_position_past_the_end_of_the_track() {
        let now = Instant::now();
        let state = playing_from_start(now);

        assert_eq!(state.position(now + LATE), TRACK_LENGTH);
    }

    #[test]
    fn a_jump_within_the_same_track_is_reported_as_seeked() {
        let now = Instant::now();
        let mut state = playing_from_start(now);

        let continuity =
            state.set_playback(PlaybackState::Playing, JUMP_TARGET, now + FIVE_SECONDS);

        assert_eq!(continuity, Continuity::Jumped);
        assert_eq!(state.position(now + FIVE_SECONDS), JUMP_TARGET);
    }

    #[test]
    fn a_position_that_matches_the_extrapolation_is_not_a_seek() {
        let now = Instant::now();
        let mut state = playing_from_start(now);

        let continuity = state.set_playback(
            PlaybackState::Paused,
            START + FIVE_SECONDS,
            now + FIVE_SECONDS,
        );

        assert_eq!(continuity, Continuity::Continuous);
    }

    #[test]
    fn the_first_position_of_a_new_track_is_not_a_seek() {
        let now = Instant::now();
        let mut state = playing_from_start(now);

        state.set_track(track(), now);
        let continuity = state.set_playback(PlaybackState::Playing, JUMP_TARGET, now);

        assert_eq!(continuity, Continuity::Continuous);
    }

    #[test]
    fn every_track_gets_a_new_track_id() {
        let now = Instant::now();
        let mut state = MprisState::new(now);
        assert_eq!(state.track_id(), NO_TRACK_PATH);

        state.set_track(track(), now);
        let first = state.track_id();
        state.set_track(track(), now);

        assert_ne!(first, state.track_id());
        assert_ne!(first, NO_TRACK_PATH);
    }

    #[test]
    fn set_position_only_seeks_the_current_track_within_its_length() {
        let now = Instant::now();
        let state = playing_from_start(now);
        let current = state.track_id();

        assert_eq!(
            state.position_request(&current, micros(JUMP_TARGET)),
            Some(MediaControlRequest::SeekTo(JUMP_TARGET))
        );
        assert_eq!(
            state.position_request(NO_TRACK_PATH, micros(JUMP_TARGET)),
            None
        );
        assert_eq!(state.position_request(&current, micros(LATE)), None);
        assert_eq!(state.position_request(&current, -1), None);
    }

    #[test]
    fn maps_a_signed_seek_offset_to_a_direction() {
        assert_eq!(
            seek_request(-TEN_SECONDS_MICROS),
            Some(MediaControlRequest::SeekBy(SeekOffset {
                direction: SeekDirection::Backward,
                amount: Duration::from_secs(10),
            }))
        );
        assert_eq!(
            seek_request(TEN_SECONDS_MICROS),
            Some(MediaControlRequest::SeekBy(SeekOffset {
                direction: SeekDirection::Forward,
                amount: Duration::from_secs(10),
            }))
        );
        assert_eq!(seek_request(0), None);
    }
}
