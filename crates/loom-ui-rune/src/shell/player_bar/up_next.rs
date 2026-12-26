use rune::{Cx, El};

use super::{Player, Shell};
use crate::shell::library::Browser;
use crate::theme::ActiveTheme;

pub(super) fn render(
    panel: El,
    _browser: &Browser,
    _player: &Player,
    _cx: &Cx<Shell>,
    _theme: &ActiveTheme,
    _scale: f32,
) -> El {
    panel
}
