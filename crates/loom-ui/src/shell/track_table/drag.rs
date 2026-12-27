use std::sync::Arc;

use loom_domain::Track;
use rune::El;

use super::row_view::Rows;
use super::{Edit, move_edit};
use crate::shell::row_drag::{ReorderableRows, RowsShown};

impl Rows {
    pub(super) fn draggable(&self, element: El, index: usize, track: &Track, edit: Edit) -> El {
        let count = self.tracks.len();
        ReorderableRows {
            list: self.id,
            shown: RowsShown::Table(Arc::clone(&self.tracks)),
            count,
            palette: self.palette,
            scale: self.scale,
        }
        .attach(
            element,
            index,
            track.title.clone(),
            move |shell, from, to, tx| {
                if let Some(change) = move_edit(from, to, count) {
                    edit(shell, change, tx);
                }
            },
        )
    }
}
