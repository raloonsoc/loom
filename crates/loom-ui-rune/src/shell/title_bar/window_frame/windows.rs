use rune::{Cx, El};

use crate::shell::Shell;

use super::traffic_lights;

pub(in crate::shell::title_bar) const LEADING_INSET: f32 = 0.0;
pub(in crate::shell::title_bar) const CONTROLS: bool = false;
pub(in crate::shell::title_bar) const OWN_FRAME: bool = true;

pub(in crate::shell::title_bar) fn window_controls(cx: &Cx<Shell>) -> El {
    traffic_lights::render(cx)
}
