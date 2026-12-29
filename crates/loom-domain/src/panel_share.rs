use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct PanelShare(f32);

impl Eq for PanelShare {}

#[derive(Debug, Clone, Copy, PartialEq, Error)]
#[error("a panel share must be above 0 and below 1, got {0}")]
pub struct InvalidPanelShare(f32);

impl PanelShare {
    #[must_use]
    pub const fn fraction(self) -> f32 {
        self.0
    }
}

impl TryFrom<f32> for PanelShare {
    type Error = InvalidPanelShare;

    fn try_from(fraction: f32) -> Result<Self, Self::Error> {
        if fraction > 0.0 && fraction < 1.0 {
            Ok(Self(fraction))
        } else {
            Err(InvalidPanelShare(fraction))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PanelShare;

    #[test]
    fn a_share_leaves_room_for_both_sides() {
        for fraction in [-0.2, 0.0, 1.0, 1.5, f32::NAN, f32::INFINITY] {
            assert!(PanelShare::try_from(fraction).is_err(), "{fraction}");
        }
        assert_eq!(PanelShare::try_from(0.4).map(PanelShare::fraction), Ok(0.4));
    }
}
