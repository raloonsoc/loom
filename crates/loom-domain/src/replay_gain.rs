use thiserror::Error;

const DECIBELS_PER_AMPLITUDE_DECADE: f32 = 20.0;
const DECADE: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum InvalidLoudness {
    #[error("a gain must be a finite number of decibels")]
    Gain,
    #[error("a peak must be a finite amplitude above zero")]
    Peak,
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Decibels(f32);

impl Eq for Decibels {}

impl Decibels {
    pub const ZERO: Self = Self(0.0);

    #[must_use]
    pub const fn value(self) -> f32 {
        self.0
    }

    #[must_use]
    pub fn amplitude(self) -> f32 {
        DECADE.powf(self.0 / DECIBELS_PER_AMPLITUDE_DECADE)
    }
}

impl TryFrom<f32> for Decibels {
    type Error = InvalidLoudness;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        if !value.is_finite() {
            return Err(InvalidLoudness::Gain);
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Peak(f32);

impl Eq for Peak {}

impl Peak {
    #[must_use]
    pub const fn amplitude(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for Peak {
    type Error = InvalidLoudness;

    fn try_from(value: f32) -> Result<Self, Self::Error> {
        if !value.is_finite() || value <= 0.0 {
            return Err(InvalidLoudness::Peak);
        }
        Ok(Self(value))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ReplayGain {
    pub track_gain: Option<Decibels>,
    pub album_gain: Option<Decibels>,
    pub track_peak: Option<Peak>,
    pub album_peak: Option<Peak>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOLERANCE: f32 = 1e-4;

    #[test]
    fn keeps_the_sign_of_a_negative_gain() {
        assert_eq!(Decibels::try_from(-6.5).map(Decibels::value), Ok(-6.5));
    }

    #[test]
    fn rejects_a_gain_that_is_not_finite() {
        assert_eq!(Decibels::try_from(f32::NAN), Err(InvalidLoudness::Gain));
        assert_eq!(
            Decibels::try_from(f32::INFINITY),
            Err(InvalidLoudness::Gain)
        );
    }

    #[test]
    fn rejects_a_peak_that_is_not_positive() {
        for value in [0.0, -0.5, f32::NAN] {
            assert_eq!(Peak::try_from(value), Err(InvalidLoudness::Peak), "{value}");
        }
    }

    #[test]
    fn converts_decibels_to_an_amplitude_factor() -> Result<(), InvalidLoudness> {
        assert!((Decibels::ZERO.amplitude() - 1.0).abs() < TOLERANCE);
        assert!((Decibels::try_from(20.0)?.amplitude() - 10.0).abs() < TOLERANCE);
        assert!((Decibels::try_from(-6.0)?.amplitude() - 0.501_187).abs() < TOLERANCE);

        Ok(())
    }

    #[test]
    fn a_track_without_loudness_data_has_no_gain_or_peak() {
        let replay_gain = ReplayGain::default();

        assert_eq!(replay_gain.track_gain, None);
        assert_eq!(replay_gain.album_gain, None);
        assert_eq!(replay_gain.track_peak, None);
        assert_eq!(replay_gain.album_peak, None);
    }
}
