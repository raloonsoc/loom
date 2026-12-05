use std::rc::Rc;

use gpui_kit::{Action, App, KeyBinding, KeyBindingContextPredicate, actions};

actions!(loom, [ShowAlbums, ShowArtists]);

pub(crate) const APP_SHELL_CONTEXT: &str = "AppShell";
pub(crate) const SHOW_ALBUMS_KEYS: &str = "secondary-1";
pub(crate) const SHOW_ARTISTS_KEYS: &str = "secondary-2";

/// # Errors
///
/// Returns an error if a keystroke or the key context cannot be parsed.
pub fn bind_keys(cx: &mut App) -> gpui_kit::Result<()> {
    let context = Rc::new(KeyBindingContextPredicate::parse(APP_SHELL_CONTEXT)?);
    let actions: [(&str, Box<dyn Action>); 2] = [
        (SHOW_ALBUMS_KEYS, Box::new(ShowAlbums)),
        (SHOW_ARTISTS_KEYS, Box::new(ShowArtists)),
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
