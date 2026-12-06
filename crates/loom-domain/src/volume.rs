use thiserror::Error;

const MAX_PERCENT: u8 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Volume(u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("volume must be between 0 and {MAX_PERCENT}%, got {0}%")]
pub struct VolumeError(u8);

impl Volume {
    pub const MUTED: Self = Self(0);
    pub const FULL: Self = Self(MAX_PERCENT);

    #[must_use]
    pub fn gain(self) -> f32 {
        f32::from(self.0) / f32::from(MAX_PERCENT)
    }

    #[must_use]
    pub const fn percent(self) -> u8 {
        self.0
    }
}

impl Default for Volume {
    fn default() -> Self {
        Self::FULL
    }
}

impl TryFrom<u8> for Volume {
    type Error = VolumeError;

    fn try_from(percent: u8) -> Result<Self, Self::Error> {
        if percent > MAX_PERCENT {
            return Err(VolumeError(percent));
        }
        Ok(Self(percent))
    }
}

#[cfg(test)]
mod tests {
    use super::{Volume, VolumeError};

    #[test]
    fn rejects_a_volume_above_one_hundred_percent() {
        assert_eq!(Volume::try_from(101), Err(VolumeError(101)));
    }

    #[test]
    fn maps_the_percentage_linearly_to_a_gain() {
        let half = Volume::try_from(50).map(Volume::gain);

        assert_eq!(half, Ok(0.5));
        assert!((Volume::FULL.gain() - 1.0).abs() < f32::EPSILON);
        assert!(Volume::MUTED.gain().abs() < f32::EPSILON);
    }

    #[test]
    fn defaults_to_full_volume() {
        assert_eq!(Volume::default(), Volume::FULL);
    }
}
