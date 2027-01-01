use rune::{Cx, El, el};

use crate::Palette;
use crate::shell::Shell;

mod traffic_lights;

const MACOS_LEADING_INSET: f32 = 68.0;
const NO_LEADING_INSET: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::shell) enum WindowFrame {
    Macos,
    OwnControls,
}

impl WindowFrame {
    pub(in crate::shell) const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::OwnControls
        }
    }

    pub(super) fn leading_inset(self, cx: &Cx<Shell>) -> f32 {
        if self.shows_host_controls(cx) {
            MACOS_LEADING_INSET
        } else {
            NO_LEADING_INSET
        }
    }

    pub(super) fn shows_host_controls(self, cx: &Cx<Shell>) -> bool {
        self.host_controls() && !cx.is_full_screen()
    }

    pub(super) const fn host_controls(self) -> bool {
        matches!(self, Self::Macos)
    }

    pub(super) const fn own_frame(self) -> bool {
        matches!(self, Self::OwnControls)
    }

    pub(super) fn window_controls(self, palette: &Palette, cx: &Cx<Shell>) -> El {
        match self {
            Self::Macos => el(),
            Self::OwnControls => traffic_lights::render(palette, cx),
        }
    }
}
