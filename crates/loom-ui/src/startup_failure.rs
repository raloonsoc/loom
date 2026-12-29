use rune::{App, AppSpec};

use crate::theme::{FONT_FAMILIES, FONTS};

#[cfg(test)]
mod tests;
mod view;

const APP_NAME: &str = "Loom";
const WINDOW_SIZE: (f32, f32) = (480.0, 300.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartupFailure {
    NewerData,
    DataUnavailable,
    ConfigFolderUnavailable,
    InvalidLogFilter,
}

pub struct StartupFailureWindow {
    failure: StartupFailure,
}

impl StartupFailure {
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::NewerData => "Loom needs an update",
            Self::DataUnavailable => "Loom can't open its data",
            Self::ConfigFolderUnavailable | Self::InvalidLogFilter => "Loom can't start",
        }
    }

    #[must_use]
    pub const fn cause(self) -> &'static str {
        match self {
            Self::NewerData => {
                "A newer version of Loom has already used your data, and this version can't read it. Your data has not been changed."
            }
            Self::DataUnavailable => {
                "Your servers, settings and history could not be read. The log in Loom's config folder has the details."
            }
            Self::ConfigFolderUnavailable => "Loom can't write to its config folder.",
            Self::InvalidLogFilter => {
                "The LOOM_LOG environment variable is not a valid log filter."
            }
        }
    }

    #[must_use]
    pub const fn remedy(self) -> &'static str {
        match self {
            Self::NewerData => {
                "Install the latest version from github.com/raloonsoc/loom/releases. If you were using nightly builds, install the latest nightly."
            }
            Self::DataUnavailable => "Close any other copy of Loom and open it again.",
            Self::ConfigFolderUnavailable => {
                "Check that the disk has free space and that you can write to your user's config folder, then open Loom again."
            }
            Self::InvalidLogFilter => "Correct it or remove it, then open Loom again.",
        }
    }
}

#[must_use]
pub fn startup_failure_app(failure: StartupFailure) -> App<StartupFailureWindow> {
    App::new(AppSpec {
        fonts: FONTS,
        families: FONT_FAMILIES,
        min_size: Some(WINDOW_SIZE),
        ..AppSpec::without_init(APP_NAME, WINDOW_SIZE, view::render)
    })
    .with_state(StartupFailureWindow { failure })
    .centered()
}
