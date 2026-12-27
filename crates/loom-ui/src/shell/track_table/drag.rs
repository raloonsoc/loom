use std::sync::Arc;

use loom_domain::Track;
use rune::{DragPayload, El, Haptic, ImpactStrength, PayloadHoverPhase, Spring, el, text};

use super::row_view::Rows;
use super::{Edit, move_edit};
use crate::shell::Shell;
use crate::theme::gpui_text_style;

const REORDER_HAPTIC: Haptic = Haptic::Impact(ImpactStrength::Light);
const PREVIEW_PADDING: f32 = 8.0;
const PREVIEW_BORDER: f32 = 1.0;

struct DraggedRow {
    table: &'static str,
    tracks: Arc<[Track]>,
    index: usize,
}

impl Rows {
    pub(super) fn draggable(&self, element: El, index: usize, track: &Track, edit: Edit) -> El {
        let table = self.id;
        let tracks = Arc::clone(&self.tracks);
        let label = track.title.clone();
        let palette = self.palette;
        let scale = self.scale;
        let element = element
            .on_drag_payload(move |_: &Shell| {
                Some(DragPayload::new(DraggedRow {
                    table,
                    tracks: Arc::clone(&tracks),
                    index,
                }))
            })
            .on_payload_drag_end(move |shell: &mut Shell, _, _| {
                if shell.track_drop_hover.is_some_and(|(key, _)| key == table) {
                    shell.track_drop_hover = None;
                }
            })
            .drag_preview(move |_: &Shell| {
                el().px(PREVIEW_PADDING)
                    .py(PREVIEW_PADDING)
                    .radius(super::row_view::ROW_RADIUS)
                    .fill(palette.raised_surface.into())
                    .border_layout()
                    .border(PREVIEW_BORDER, palette.border.into())
                    .motion(Spring::NONE)
                    .child(text(label.clone()).font(gpui_text_style(
                        super::row_view::ROW_TEXT_SIZE,
                        super::row_view::REGULAR,
                        scale,
                    )))
            });
        self.drop_target(element, edit, index)
    }

    fn drop_target(&self, element: El, edit: Edit, index: usize) -> El {
        let table = self.id;
        let tracks = Arc::clone(&self.tracks);
        let count = tracks.len();
        element
            .accepts_payload(move |_: &Shell, payload| {
                payload
                    .downcast_ref::<DraggedRow>()
                    .is_some_and(|drag| drag.table == table && Arc::ptr_eq(&tracks, &drag.tracks))
            })
            .on_payload_hover(move |shell: &mut Shell, hover, _| {
                if hover.phase() == PayloadHoverPhase::Leave {
                    if shell.track_drop_hover == Some((table, index)) {
                        shell.track_drop_hover = None;
                    }
                } else {
                    shell.track_drop_hover = Some((table, index));
                }
            })
            .on_payload_drop_as(move |shell, drag: &DraggedRow, _, tx| {
                if let Some(change) = move_edit(drag.index, index, count) {
                    tx.haptic(REORDER_HAPTIC);
                    edit(shell, change, tx);
                }
            })
    }
}
