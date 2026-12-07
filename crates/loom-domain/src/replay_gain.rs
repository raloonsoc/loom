use thiserror::Error;

const DECIBELS_PER_AMPLITUDE_DECADE: f32 = 20.0;
const DECADE: f32 = 10.0;
const UNITY: f32 = 1.0;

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

impl ReplayGain {
    fn track(self) -> Option<Loudness> {
        self.track_gain.map(|gain| Loudness {
            gain,
            peak: self.track_peak,
        })
    }

    fn album(self) -> Option<Loudness> {
        self.album_gain.map(|gain| Loudness {
            gain,
            peak: self.album_peak,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Loudness {
    gain: Decibels,
    peak: Option<Peak>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum NormalizationMode {
    #[default]
    Off,
    Track,
    Album,
    Automatic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlayContext {
    AlbumRun,
    Mixed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Normalization {
    pub mode: NormalizationMode,
    pub preamp: Decibels,
}

impl Normalization {
    #[must_use]
    pub fn amplitude(self, replay_gain: ReplayGain, context: PlayContext) -> f32 {
        let Some(loudness) = self.loudness(replay_gain, context) else {
            return UNITY;
        };
        let wanted = Decibels(loudness.gain.0 + self.preamp.0).amplitude();
        let peak = loudness.peak.map_or(UNITY, Peak::amplitude);
        wanted.min(UNITY / peak)
    }

    fn loudness(self, replay_gain: ReplayGain, context: PlayContext) -> Option<Loudness> {
        let track = replay_gain.track().or_else(|| replay_gain.album());
        let album = replay_gain.album().or_else(|| replay_gain.track());
        match (self.mode, context) {
            (NormalizationMode::Off, _) => None,
            (NormalizationMode::Track, _) | (NormalizationMode::Automatic, PlayContext::Mixed) => {
                track
            }
            (NormalizationMode::Album, _)
            | (NormalizationMode::Automatic, PlayContext::AlbumRun) => album,
        }
    }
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

    fn loud_track() -> Result<ReplayGain, InvalidLoudness> {
        Ok(ReplayGain {
            track_gain: Some(Decibels::try_from(-6.0)?),
            album_gain: Some(Decibels::try_from(-3.0)?),
            track_peak: Some(Peak::try_from(0.5)?),
            album_peak: Some(Peak::try_from(0.5)?),
        })
    }

    fn normalization(mode: NormalizationMode) -> Normalization {
        Normalization {
            mode,
            preamp: Decibels::ZERO,
        }
    }

    fn assert_amplitude(actual: f32, decibels: f32) -> Result<(), InvalidLoudness> {
        let expected = Decibels::try_from(decibels)?.amplitude();
        assert!(
            (actual - expected).abs() < TOLERANCE,
            "{actual} is not {expected}"
        );
        Ok(())
    }

    #[test]
    fn leaves_the_level_alone_when_normalization_is_off() -> Result<(), InvalidLoudness> {
        let amplitude =
            normalization(NormalizationMode::Off).amplitude(loud_track()?, PlayContext::AlbumRun);

        assert_amplitude(amplitude, 0.0)
    }

    #[test]
    fn applies_the_track_or_album_gain_as_chosen() -> Result<(), InvalidLoudness> {
        let track = loud_track()?;

        assert_amplitude(
            normalization(NormalizationMode::Track).amplitude(track, PlayContext::AlbumRun),
            -6.0,
        )?;
        assert_amplitude(
            normalization(NormalizationMode::Album).amplitude(track, PlayContext::Mixed),
            -3.0,
        )
    }

    #[test]
    fn automatic_uses_the_album_gain_only_inside_an_album_run() -> Result<(), InvalidLoudness> {
        let automatic = normalization(NormalizationMode::Automatic);
        let track = loud_track()?;

        assert_amplitude(automatic.amplitude(track, PlayContext::AlbumRun), -3.0)?;
        assert_amplitude(automatic.amplitude(track, PlayContext::Mixed), -6.0)
    }

    #[test]
    fn album_mode_falls_back_to_the_track_gain() -> Result<(), InvalidLoudness> {
        let track = ReplayGain {
            album_gain: None,
            ..loud_track()?
        };

        assert_amplitude(
            normalization(NormalizationMode::Album).amplitude(track, PlayContext::AlbumRun),
            -6.0,
        )
    }

    #[test]
    fn adds_the_preamp_to_the_gain() -> Result<(), InvalidLoudness> {
        let boosted = Normalization {
            mode: NormalizationMode::Track,
            preamp: Decibels::try_from(2.0)?,
        };

        assert_amplitude(boosted.amplitude(loud_track()?, PlayContext::Mixed), -4.0)
    }

    #[test]
    fn limits_a_positive_gain_so_the_peak_never_clips() -> Result<(), InvalidLoudness> {
        let quiet = ReplayGain {
            track_gain: Some(Decibels::try_from(6.0)?),
            track_peak: Some(Peak::try_from(0.9)?),
            ..ReplayGain::default()
        };

        let amplitude =
            normalization(NormalizationMode::Track).amplitude(quiet, PlayContext::Mixed);

        assert!(amplitude * 0.9 <= 1.0 + f32::EPSILON);
        assert!(amplitude > 1.0);
        Ok(())
    }

    #[test]
    fn never_boosts_a_track_whose_peak_is_unknown() -> Result<(), InvalidLoudness> {
        let quiet = ReplayGain {
            track_gain: Some(Decibels::try_from(6.0)?),
            ..ReplayGain::default()
        };

        assert_amplitude(
            normalization(NormalizationMode::Track).amplitude(quiet, PlayContext::Mixed),
            0.0,
        )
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
