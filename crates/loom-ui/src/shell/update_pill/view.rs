use rune::{Cursor, El, Spring, row, text};

use super::{Shell, UpdateStage};
use crate::ActiveTheme;
use crate::theme::{Palette, Rgba, gpui_text_style};
use crate::visual::hoverable;
use crate::visual::spinner;

pub(super) const UPDATE_PILL_ID: &str = "title-bar-update";
const UPDATING_LABEL: &str = "Updating…";
const PILL_HEIGHT: f32 = 26.0;
const PILL_PADDING_X: f32 = 12.0;
const PILL_GAP: f32 = 8.0;
const PILL_MARGIN_RIGHT: f32 = 8.0;
const PILL_BORDER: f32 = 1.0;
const PILL_TEXT_SIZE: f32 = 12.0;
const PILL_TEXT_WEIGHT: f32 = 400.0;
const MARKER_SIZE: f32 = 7.0;
const SPINNER_SIZE: f32 = 12.0;

struct PillColors {
    background: Rgba,
    border: Rgba,
    text: Rgba,
    marker: Rgba,
}

impl Shell {
    pub(in crate::shell) fn render_update_pill(
        &self,
        theme: &ActiveTheme,
        scale: f32,
    ) -> Option<El> {
        let updates = self.self_updates.as_ref()?;
        let palette = &theme.palette;
        let (message, colors) = match &updates.stage {
            UpdateStage::Hidden => return None,
            UpdateStage::Available(_, message) => (message.as_str(), PillColors::offer(palette)),
            UpdateStage::Preparing(_) => (UPDATING_LABEL, PillColors::busy(palette)),
            UpdateStage::Failed(_, message) => (message.as_str(), PillColors::failure(palette)),
        };
        let busy = matches!(updates.stage, UpdateStage::Preparing(_));
        let marker = if busy {
            spinner(SPINNER_SIZE, colors.marker)
        } else {
            row()
                .size(MARKER_SIZE, MARKER_SIZE)
                .radius(MARKER_SIZE / 2.0)
                .fill(colors.marker.into())
        };
        let base = if busy {
            row()
        } else {
            hoverable(row(), palette)
        };
        let pill = base
            .key(UPDATE_PILL_ID)
            .h(PILL_HEIGHT)
            .mr(PILL_MARGIN_RIGHT)
            .px(PILL_PADDING_X)
            .shrink_by(0.0)
            .items_center()
            .gap(PILL_GAP)
            .radius(PILL_HEIGHT / 2.0)
            .border_layout()
            .border(PILL_BORDER, colors.border.into())
            .fill(colors.background.into())
            .motion(Spring::NONE)
            .child(marker)
            .child(
                text(message.to_owned())
                    .font(gpui_text_style(PILL_TEXT_SIZE, PILL_TEXT_WEIGHT, scale))
                    .color(colors.text.into()),
            );
        if busy {
            return Some(pill);
        }
        Some(
            pill.cursor(Cursor::Pointer)
                .on_press(Self::restart_to_update),
        )
    }
}

impl PillColors {
    fn offer(palette: &Palette) -> Self {
        Self {
            background: palette.raised_surface,
            border: palette.border,
            text: palette.text,
            marker: palette.accent,
        }
    }

    fn busy(palette: &Palette) -> Self {
        Self {
            background: palette.raised_surface,
            border: palette.border,
            text: palette.muted_text,
            marker: palette.muted_text,
        }
    }

    fn failure(palette: &Palette) -> Self {
        Self {
            background: palette.danger_surface,
            border: palette.danger_border,
            text: palette.danger_text,
            marker: palette.danger,
        }
    }
}
