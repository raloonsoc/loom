use rune::{El, text};

pub(crate) fn truncated_text(content: &str) -> El {
    text(content.to_owned())
        .truncate()
        .help_when_truncated(content)
}
