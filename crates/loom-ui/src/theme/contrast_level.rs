use loom_domain::ContrastPreference;
use rune::SystemContrast;

use super::contrast_theme::ContrastTheme;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum ContrastLevel {
    #[default]
    Standard,
    Increased,
    Theme(ContrastTheme),
}

impl ContrastLevel {
    #[must_use]
    pub fn of_system(theme: Option<SystemContrast>, increased: bool) -> Self {
        match theme {
            Some(theme) => Self::Theme(theme.into()),
            None if increased => Self::Increased,
            None => Self::Standard,
        }
    }

    #[must_use]
    pub const fn resolve(preference: ContrastPreference, system: Self) -> Self {
        match preference {
            ContrastPreference::System => system,
            ContrastPreference::Standard => Self::Standard,
            ContrastPreference::Increased => Self::Increased,
        }
    }

    #[must_use]
    pub const fn is_increased(self) -> bool {
        matches!(self, Self::Increased | Self::Theme(_))
    }

    #[must_use]
    pub const fn theme(self) -> Option<ContrastTheme> {
        match self {
            Self::Theme(theme) => Some(theme),
            Self::Standard | Self::Increased => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast_theme::samples::aquatic;

    #[test]
    fn a_contrast_theme_wins_over_the_increased_contrast_it_turns_on() {
        assert_eq!(
            ContrastLevel::of_system(Some(aquatic()), true).theme(),
            Some(aquatic().into())
        );
        assert_eq!(
            ContrastLevel::of_system(None, true),
            ContrastLevel::Increased
        );
        assert_eq!(
            ContrastLevel::of_system(None, false),
            ContrastLevel::Standard
        );
    }

    #[test]
    fn the_preference_decides_and_system_follows_the_operating_system() {
        let theme = ContrastLevel::Theme(aquatic().into());
        for system in [ContrastLevel::Standard, ContrastLevel::Increased, theme] {
            assert_eq!(
                ContrastLevel::resolve(ContrastPreference::System, system),
                system
            );
            assert_eq!(
                ContrastLevel::resolve(ContrastPreference::Standard, system),
                ContrastLevel::Standard
            );
            assert_eq!(
                ContrastLevel::resolve(ContrastPreference::Increased, system),
                ContrastLevel::Increased
            );
        }
    }
}
