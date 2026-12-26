use rune::{Action as _, App, MenuItem, Shortcut, Tx};

use crate::keymap::OpenSettings;
use crate::shell::Shell;

pub const SETTINGS_LABEL: &str = "Settings…";
pub const SETTINGS_SHORTCUT: &str = "cmd+,";

fn dispatch_open_settings(_: &mut Shell, tx: &mut Tx) {
    tx.dispatch_typed_action::<OpenSettings>();
}

#[must_use]
pub fn settings_item() -> MenuItem<Shell> {
    let item = MenuItem::new(SETTINGS_LABEL, dispatch_open_settings)
        .id(OpenSettings::ID)
        .keys_first();
    match SETTINGS_SHORTCUT.parse::<Shortcut>() {
        Ok(shortcut) => item.key_equivalent(shortcut),
        Err(error) => {
            tracing::warn!(%error, shortcut = SETTINGS_SHORTCUT, "the settings shortcut could not be parsed");
            item
        }
    }
}

#[must_use]
pub fn add_app_menu(app: App<Shell>) -> App<Shell> {
    app.menu_item(settings_item())
}

#[cfg(test)]
mod tests {
    use rune::{Action as _, Shortcut};

    use super::{SETTINGS_LABEL, SETTINGS_SHORTCUT, settings_item};
    use crate::keymap::OpenSettings;

    #[test]
    fn the_app_menu_offers_settings() {
        let item = settings_item();
        assert_eq!(item.title(), SETTINGS_LABEL);
        assert_eq!(SETTINGS_LABEL, "Settings…");
        assert_eq!(item.item_id(), OpenSettings::ID);
        assert!(item.is_keys_first());
        let parsed = SETTINGS_SHORTCUT.parse::<Shortcut>();
        assert!(parsed.is_ok(), "settings shortcut parses: {parsed:?}");
        if let Ok(shortcut) = parsed {
            assert_eq!(item.key_equivalent_shortcut(), Some(&shortcut));
        }
    }
}
