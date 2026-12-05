use std::{
    num::{NonZeroU16, NonZeroU32},
    time::Duration,
};

const NANOS_PER_SECOND: u128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SampleRate(pub NonZeroU32);

impl SampleRate {
    pub(crate) fn frames_in(self, duration: Duration) -> u64 {
        let frames = duration.as_nanos() * u128::from(self.0.get()) / NANOS_PER_SECOND;
        u64::try_from(frames).unwrap_or(u64::MAX)
    }

    pub(crate) fn duration_of(self, frames: u64) -> Duration {
        let nanos = u128::from(frames) * NANOS_PER_SECOND / u128::from(self.0.get());
        Duration::from_nanos(u64::try_from(nanos).unwrap_or(u64::MAX))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ChannelCount(pub NonZeroU16);

impl From<ChannelCount> for usize {
    fn from(channels: ChannelCount) -> Self {
        usize::from(channels.0.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct AudioFormat {
    pub sample_rate: SampleRate,
    pub channels: ChannelCount,
}

#[cfg(test)]
mod tests {
    use std::{num::NonZeroU32, time::Duration};

    use super::SampleRate;

    const RATE: SampleRate = SampleRate(NonZeroU32::new(8_000).unwrap());

    #[test]
    fn converts_between_durations_and_frames() {
        assert_eq!(RATE.frames_in(Duration::from_millis(1_500)), 12_000);
        assert_eq!(RATE.duration_of(12_000), Duration::from_millis(1_500));
    }

    #[test]
    fn rounds_partial_frames_down() {
        assert_eq!(RATE.frames_in(Duration::from_micros(200)), 1);
    }
}
