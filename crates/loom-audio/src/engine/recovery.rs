use std::time::{Duration, Instant};

use loom_domain::StreamInterruption;

use crate::AudioFormat;

const PROGRESS_INTERVAL: Duration = Duration::from_millis(100);
const BUFFERING_DELAY: Duration = Duration::from_millis(300);
const LOADING_BUFFERING_DELAY: Duration = Duration::from_millis(500);
const STALLED_DELAY: Duration = Duration::from_secs(4);
const REBUFFER_DURATION: Duration = Duration::from_millis(200);
const RECONNECT_BASE_DELAY: Duration = Duration::from_secs(1);
const STABLE_PLAYBACK_DURATION: Duration = Duration::from_secs(5);
const NATIVE_OPEN_TIMEOUT: Duration = Duration::from_secs(20);
const OUTPUT_IDLE_DELAY: Duration = Duration::from_secs(10);
const NEXT_TRACK_LEAD: Duration = Duration::from_secs(10);
const MAX_RECONNECT_ATTEMPTS: u8 = 3;
const MAX_BACKOFF_SHIFT: u32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StreamTiming {
    pub progress_interval: Duration,
    pub buffering_delay: Duration,
    pub loading_buffering_delay: Duration,
    pub stalled_delay: Duration,
    pub rebuffer_duration: Duration,
    pub reconnect_base_delay: Duration,
    pub stable_playback_duration: Duration,
    pub native_open_timeout: Duration,
    pub max_reconnect_attempts: u8,
    pub output_idle_delay: Duration,
    pub next_track_lead: Duration,
}

impl Default for StreamTiming {
    fn default() -> Self {
        Self {
            progress_interval: PROGRESS_INTERVAL,
            buffering_delay: BUFFERING_DELAY,
            loading_buffering_delay: LOADING_BUFFERING_DELAY,
            stalled_delay: STALLED_DELAY,
            rebuffer_duration: REBUFFER_DURATION,
            reconnect_base_delay: RECONNECT_BASE_DELAY,
            stable_playback_duration: STABLE_PLAYBACK_DURATION,
            native_open_timeout: NATIVE_OPEN_TIMEOUT,
            max_reconnect_attempts: MAX_RECONNECT_ATTEMPTS,
            output_idle_delay: OUTPUT_IDLE_DELAY,
            next_track_lead: NEXT_TRACK_LEAD,
        }
    }
}

impl StreamTiming {
    #[must_use]
    pub(super) fn reconnect_delay(self, attempt: u8) -> Duration {
        let shift = u32::from(attempt.saturating_sub(1)).min(MAX_BACKOFF_SHIFT);
        self.reconnect_base_delay.saturating_mul(1_u32 << shift)
    }

    #[must_use]
    pub(super) fn rebuffer_samples(self, format: AudioFormat) -> usize {
        let frames = format.sample_rate.frames_in(self.rebuffer_duration);
        usize::try_from(frames)
            .unwrap_or(usize::MAX)
            .saturating_mul(usize::from(format.channels))
            .max(usize::from(format.channels))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RecoveryPhase {
    WaitingUntil(Instant),
    Attempting,
    Confirming,
    Exhausted,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Recovery {
    pub(super) resume_at: Duration,
    pub(super) track_started: bool,
    pub(super) attempt: u8,
    pub(super) reason: StreamInterruption,
    pub(super) phase: RecoveryPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct PausedRecovery {
    pub(super) resume_at: Duration,
    pub(super) track_started: bool,
}

#[cfg(test)]
mod tests {
    use std::{
        num::{NonZeroU16, NonZeroU32},
        time::Duration,
    };

    use super::StreamTiming;
    use crate::{AudioFormat, ChannelCount, SampleRate};

    #[test]
    fn reconnect_delay_doubles_with_each_attempt() {
        let timing = StreamTiming::default();

        assert_eq!(timing.reconnect_delay(1), Duration::from_secs(1));
        assert_eq!(timing.reconnect_delay(2), Duration::from_secs(2));
        assert_eq!(timing.reconnect_delay(3), Duration::from_secs(4));
    }

    #[test]
    fn rebuffer_samples_matches_duration_and_channel_count() {
        let timing = StreamTiming {
            rebuffer_duration: Duration::from_millis(100),
            ..StreamTiming::default()
        };
        let Some(rate) = NonZeroU32::new(10_000) else {
            return;
        };
        let Some(channels) = NonZeroU16::new(2) else {
            return;
        };
        let format = AudioFormat {
            sample_rate: SampleRate(rate),
            channels: ChannelCount(channels),
        };

        assert_eq!(timing.rebuffer_samples(format), 2_000);
    }
}
