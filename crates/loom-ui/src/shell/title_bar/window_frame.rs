use rune::{Cx, El, el};

use crate::shell::Shell;

mod traffic_lights;

const MACOS_LEADING_INSET: f32 = 68.0;
const OWN_CONTROLS_LEADING_INSET: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::shell) enum WindowFrame {
    Macos,
    OwnControls,
}

impl WindowFrame {
    pub(super) const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Macos
        } else {
            Self::OwnControls
        }
    }

    pub(super) const fn leading_inset(self) -> f32 {
        match self {
            Self::Macos => MACOS_LEADING_INSET,
            Self::OwnControls => OWN_CONTROLS_LEADING_INSET,
        }
    }

    pub(super) const fn host_controls(self) -> bool {
        matches!(self, Self::Macos)
    }

    pub(super) const fn own_frame(self) -> bool {
        matches!(self, Self::OwnControls)
    }

    pub(super) fn window_controls(self, cx: &Cx<Shell>) -> El {
        match self {
            Self::Macos => el(),
            Self::OwnControls => traffic_lights::render(cx),
        }
    }
}
