use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};

actions!(loom, [ShowAlbums, ShowArtists, OpenSettings]);

pub(crate) const APP_SHELL_CONTEXT: &str = "AppShell";
pub(crate) const SHOW_ALBUMS_KEYS: &str = "secondary-1";
pub(crate) const SHOW_ARTISTS_KEYS: &str = "secondary-2";
pub(crate) const OPEN_SETTINGS_KEYS: &str = "secondary-,";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shortcut {
    pub(crate) label: &'static str,
    pub(crate) keys: &'static str,
}

pub(crate) const SHORTCUTS: [Shortcut; 3] = [
    Shortcut {
        label: "Show albums",
        keys: SHOW_ALBUMS_KEYS,
    },
    Shortcut {
        label: "Show artists",
        keys: SHOW_ARTISTS_KEYS,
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
    let actions: [(&str, Box<dyn Action>); 3] = [
        (SHOW_ALBUMS_KEYS, Box::new(ShowAlbums)),
        (SHOW_ARTISTS_KEYS, Box::new(ShowArtists)),
        (OPEN_SETTINGS_KEYS, Box::new(OpenSettings)),
    ];
    let bindings = actions
        .into_iter()
        .map(|(keys, action)| {
            KeyBinding::load(keys, action, Some(Rc::clone(&context)), false, None, cx)
        })
        .collect::<Result<Vec<_>, _>>()?;

    cx.bind_keys(bindings);
    Ok(())
}
