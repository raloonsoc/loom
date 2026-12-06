use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};

actions!(
    loom,
    [
        ShowAlbums,
        ShowArtists,
        OpenSettings,
        FocusSearch,
        RefreshLibrary,
        SelectNextResult,
        SelectPreviousResult
    ]
);

pub(crate) const APP_SHELL_CONTEXT: &str = "AppShell";
pub(crate) const SHOW_ALBUMS_KEYS: &str = "secondary-1";
pub(crate) const SHOW_ARTISTS_KEYS: &str = "secondary-2";
pub(crate) const OPEN_SETTINGS_KEYS: &str = "secondary-,";
pub(crate) const FOCUS_SEARCH_KEYS: &str = "secondary-k";
pub(crate) const REFRESH_LIBRARY_KEYS: &str = "f5";
const REFRESH_LIBRARY_ALTERNATE_KEYS: &str = "secondary-r";
pub(crate) const SEARCH_FIELD_CONTEXT: &str = "SearchField";
const SEARCH_INPUT_CONTEXT: &str = "SearchField > Input";
const NEXT_RESULT_KEYS: &str = "down";
const PREVIOUS_RESULT_KEYS: &str = "up";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub(crate) label: &'static str,
    pub(crate) keys: &'static str,
}

pub(crate) const SHORTCUTS: [Shortcut; 5] = [
    Shortcut {
        label: "Search music",
        keys: FOCUS_SEARCH_KEYS,
    },
    Shortcut {
        label: "Show albums",
        keys: SHOW_ALBUMS_KEYS,
    },
    Shortcut {
        label: "Show artists",
        keys: SHOW_ARTISTS_KEYS,
    },
    Shortcut {
        label: "Refresh library",
        keys: REFRESH_LIBRARY_KEYS,
    },
    Shortcut {
        label: "Open settings",
        keys: OPEN_SETTINGS_KEYS,
    },
];

/// # Errors
///
/// Returns an error if a keystroke or the key context cannot be parsed.
pub fn bind_keys(cx: &mut App) -> gpui_kit::Result<()> {
    let context = Rc::new(KeyBindingContextPredicate::parse(APP_SHELL_CONTEXT)?);
    let search_context = Rc::new(KeyBindingContextPredicate::parse(SEARCH_INPUT_CONTEXT)?);
    let actions: [(&str, Box<dyn Action>, &Rc<KeyBindingContextPredicate>); 8] = [
        (SHOW_ALBUMS_KEYS, Box::new(ShowAlbums), &context),
        (SHOW_ARTISTS_KEYS, Box::new(ShowArtists), &context),
        (OPEN_SETTINGS_KEYS, Box::new(OpenSettings), &context),
        (FOCUS_SEARCH_KEYS, Box::new(FocusSearch), &context),
        (REFRESH_LIBRARY_KEYS, Box::new(RefreshLibrary), &context),
        (
            REFRESH_LIBRARY_ALTERNATE_KEYS,
            Box::new(RefreshLibrary),
            &context,
        ),
        (
            NEXT_RESULT_KEYS,
            Box::new(SelectNextResult),
            &search_context,
        ),
        (
            PREVIOUS_RESULT_KEYS,
            Box::new(SelectPreviousResult),
            &search_context,
        ),
    ];
    let bindings = actions
        .into_iter()
        .map(|(keys, action, context)| {
            KeyBinding::load(keys, action, Some(Rc::clone(context)), false, None, cx)
        })
        .collect::<Result<Vec<_>, _>>()?;

    cx.bind_keys(bindings);
    Ok(())
}
