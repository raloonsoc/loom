use std::sync::Arc;

use loom_domain::Track;
use rune::{DragPayload, El, Haptic, ImpactStrength, PayloadHoverPhase, Spring, Tx, el, text};

use super::Shell;
use crate::Palette;
use crate::theme::gpui_text_style;

const REORDER_HAPTIC: Haptic = Haptic::Impact(ImpactStrength::Light);
const PREVIEW_PADDING: f32 = 8.0;
const PREVIEW_BORDER: f32 = 1.0;
const PREVIEW_RADIUS: f32 = 14.0;
const PREVIEW_TEXT_SIZE: f32 = 14.0;
const PREVIEW_TEXT_WEIGHT: f32 = 400.0;

#[derive(Debug, Clone)]
pub(super) enum RowsShown {
    Table(Arc<[Track]>),
    Queue { revision: u64 },
}

impl RowsShown {
    fn still_shows(&self, dragged: &Self) -> bool {
        match (self, dragged) {
            (Self::Table(shown), Self::Table(dragged)) => Arc::ptr_eq(shown, dragged),
            (Self::Queue { revision }, Self::Queue { revision: dragged }) => revision == dragged,
            (Self::Table(_) | Self::Queue { .. }, _) => false,
        }
    }
}

struct DraggedRow {
    list: &'static str,
    shown: RowsShown,
    index: usize,
}

pub(super) struct ReorderableRows {
    pub(super) list: &'static str,
    pub(super) shown: RowsShown,
    pub(super) count: usize,
    pub(super) palette: Palette,
    pub(super) scale: f32,
}

pub(super) fn is_move(from: usize, to: usize, count: usize) -> bool {
    from != to && from < count && to < count
}

impl ReorderableRows {
    pub(super) fn attach(
        &self,
        element: El,
        index: usize,
        label: String,
        on_move: impl Fn(&mut Shell, usize, usize, &mut Tx) + 'static,
    ) -> El {
        let list = self.list;
        let shown = self.shown.clone();
        let palette = self.palette;
        let scale = self.scale;
        let element = element
            .on_drag_payload(move |_: &Shell| {
                Some(DragPayload::new(DraggedRow {
                    list,
                    shown: shown.clone(),
                    index,
                }))
            })
            .on_payload_drag_end(move |shell: &mut Shell, _, _| {
                if shell.row_drop_hover.is_some_and(|(key, _)| key == list) {
                    shell.row_drop_hover = None;
                }
            })
            .drag_preview(move |_: &Shell| {
                el().px(PREVIEW_PADDING)
                    .py(PREVIEW_PADDING)
                    .radius(PREVIEW_RADIUS)
                    .fill(palette.raised_surface.into())
                    .border_layout()
                    .border(PREVIEW_BORDER, palette.border.into())
                    .motion(Spring::NONE)
                    .child(text(label.clone()).font(gpui_text_style(
                        PREVIEW_TEXT_SIZE,
                        PREVIEW_TEXT_WEIGHT,
                        scale,
                    )))
            });
        self.drop_target(element, index, on_move)
    }

    fn drop_target(
        &self,
        element: El,
        index: usize,
        on_move: impl Fn(&mut Shell, usize, usize, &mut Tx) + 'static,
    ) -> El {
        let list = self.list;
        let shown = self.shown.clone();
        let count = self.count;
        element
            .accepts_payload(move |_: &Shell, payload| {
                payload
                    .downcast_ref::<DraggedRow>()
                    .is_some_and(|drag| drag.list == list && shown.still_shows(&drag.shown))
            })
            .on_payload_hover(move |shell: &mut Shell, hover, _| {
                if hover.phase() == PayloadHoverPhase::Leave {
                    if shell.row_drop_hover == Some((list, index)) {
                        shell.row_drop_hover = None;
                    }
                } else {
                    shell.row_drop_hover = Some((list, index));
                }
            })
            .on_payload_drop_as(move |shell, drag: &DraggedRow, _, tx| {
                if is_move(drag.index, index, count) {
                    tx.haptic(REORDER_HAPTIC);
                    on_move(shell, drag.index, index, tx);
                }
            })
    }
}
