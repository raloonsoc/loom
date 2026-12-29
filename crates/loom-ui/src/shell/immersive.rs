use std::time::SystemTime;

use rune::{Cx, El};

use super::Shell;
use super::player_bar;
use crate::theme::{Rgba, over_backdrop};
use crate::{ActiveTheme, ContrastLevel};

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(super) struct Immersion {
    pub(super) shown: f32,
    pub(super) backdrop: bool,
    pub(super) moving: bool,
}

impl Immersion {
    pub(super) fn level(self) -> f32 {
        if self.backdrop { self.shown } else { 0.0 }
    }

    pub(super) fn chrome(self, color: Rgba) -> Rgba {
        over_backdrop(color, self.level())
    }

    pub(super) fn theme(self, theme: &ActiveTheme) -> ActiveTheme {
        ActiveTheme {
            palette: theme.palette.over_backdrop(self.level()),
            ..*theme
        }
    }

    pub(super) fn covers_page(self) -> bool {
        self.shown >= 1.0
    }
}

pub(super) fn update(
    shell: &Shell,
    cx: &Cx<Shell>,
    window_active: bool,
    reduced: bool,
    contrast: ContrastLevel,
    now: SystemTime,
) -> Immersion {
    let Some(browser) = shell.browser() else {
        return Immersion::default();
    };
    let Some(player) = browser.player.as_ref() else {
        return Immersion::default();
    };
    player.update_immersion(&browser.covers, window_active, reduced, contrast, now, cx)
}

pub(super) fn render_backdrop(
    shell: &Shell,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    immersion: Immersion,
) -> Option<El> {
    let browser = shell.browser()?;
    let player = browser.player.as_ref()?;
    player_bar::backdrop::render(player, cx, theme, immersion)
}
