use rune::{Cx, El, el};

use crate::shell::Shell;

pub(in crate::shell::title_bar) const LEADING_INSET: f32 = 68.0;
pub(in crate::shell::title_bar) const CONTROLS: bool = true;
pub(in crate::shell::title_bar) const OWN_FRAME: bool = false;

pub(in crate::shell::title_bar) fn window_controls(_: &Cx<Shell>) -> El {
    el()
}
