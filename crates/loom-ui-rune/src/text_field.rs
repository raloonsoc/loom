use rune::{El, SecretInput, TextEdit, TextStyle, secret_input, text_input};

use crate::keymap::INPUT_CONTEXT;

fn field(element: El, label: impl Into<String>) -> El {
    element
        .single_line()
        .label(label)
        .key_context(INPUT_CONTEXT)
}

#[must_use]
pub fn text_field<S: 'static>(
    edit: &TextEdit,
    style: TextStyle,
    label: impl Into<String>,
    on_edit: impl for<'a> Fn(&'a mut S) -> &'a mut TextEdit + 'static,
) -> El {
    field(text_input(edit, style), label).on_edit(on_edit)
}

#[must_use]
pub(crate) fn text_field_opt<S: 'static>(
    edit: &TextEdit,
    style: TextStyle,
    label: impl Into<String>,
    on_edit: impl for<'a> Fn(&'a mut S) -> Option<&'a mut TextEdit> + 'static,
) -> El {
    field(text_input(edit, style), label).on_edit_opt(on_edit)
}

#[must_use]
pub(crate) fn secret_field<S: 'static>(
    secret: &SecretInput,
    style: TextStyle,
    label: impl Into<String>,
    on_edit: impl for<'a> Fn(&'a mut S) -> Option<&'a mut SecretInput> + 'static,
) -> El {
    field(secret_input(secret, style), label).on_secret_edit_opt(on_edit)
}
