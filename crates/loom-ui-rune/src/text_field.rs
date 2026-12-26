use rune::{El, TextEdit, TextStyle, text_input};

use crate::keymap::INPUT_CONTEXT;

#[must_use]
pub fn text_field<S: 'static>(
    edit: &TextEdit,
    style: TextStyle,
    label: impl Into<String>,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    text_input(edit, style)
        .single_line()
        .label(label)
        .key_context(INPUT_CONTEXT)
        .on_edit(on_edit)
}
