use loom_domain::PanelShare;
use rune::{Cursor, Drag, El, Phase, Spring, Transition, Tx, el};

use super::super::Player;
use super::scale::{PanelLimits, SheetScale};
use crate::Palette;
use crate::shell::Shell;

pub(in crate::shell) const DIVIDER_KEY: &str = "now-playing-divider";
pub(super) const DIVIDER_LINE_KEY: &str = "now-playing-divider-line";
const HELP: &str = "Drag to resize, double-click to reset";
const GRAB_OVER_COLUMN: f32 = 2.0;
const GRAB_WIDTH: f32 = 10.0;
const LINE_LEFT: f32 = 1.0;
const LINE_WIDTH: f32 = 3.0;
const DRAG_THRESHOLD: f32 = 3.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;

pub(super) fn render(
    player: &Player,
    palette: &Palette,
    scale: SheetScale,
    limits: PanelLimits,
) -> El {
    let panel_width = scale.panel_width();
    let line = el()
        .key(DIVIDER_LINE_KEY)
        .absolute(LINE_LEFT, 0.0)
        .w(LINE_WIDTH)
        .h_full()
        .fill(palette.muted_control.into());
    let line = if player.panel_draft.is_some() {
        line.opacity(SHOWN)
    } else {
        line.group_opacity(HIDDEN, SHOWN)
    };
    let right = panel_width + GRAB_OVER_COLUMN - GRAB_WIDTH;
    el().key(DIVIDER_KEY)
        .pin(None, Some(0.0), Some(right), None)
        .w(GRAB_WIDTH)
        .h_full()
        .motion(Spring::NONE)
        .transition(Transition::none())
        .hover_group_pointer()
        .wheel_passes_below()
        .cursor(Cursor::ResizeColumn)
        .help(HELP)
        .on_drag(move |shell: &mut Shell, drag: &mut Drag, tx: &mut Tx| {
            tx.instant();
            match drag.phase {
                Phase::Down => drag.data = panel_width,
                Phase::Move => shell.drag_panel(drag, limits),
                Phase::Up if drag.cancelled() => shell.set_panel_draft(None),
                Phase::Up => shell.keep_panel_draft(),
            }
        })
        .on_double_press(|shell: &mut Shell, tx: &mut Tx| {
            tx.instant();
            shell.change_settings(|settings| settings.now_playing_panel = None);
        })
        .child(line)
}

impl Shell {
    fn drag_panel(&mut self, drag: &Drag, limits: PanelLimits) {
        let started = self
            .player()
            .is_some_and(|player| player.panel_draft.is_some());
        if started || drag.dx.abs() >= DRAG_THRESHOLD {
            self.set_panel_draft(limits.share(drag.data - drag.dx));
        }
    }

    fn set_panel_draft(&mut self, draft: Option<PanelShare>) {
        if let Some(player) = self.player_mut() {
            player.panel_draft = draft;
        }
    }

    fn keep_panel_draft(&mut self) {
        let draft = self
            .player_mut()
            .and_then(|player| player.panel_draft.take());
        if draft.is_some() {
            self.change_settings(|settings| settings.now_playing_panel = draft);
        }
    }
}
