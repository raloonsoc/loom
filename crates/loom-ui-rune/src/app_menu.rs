use rune::{Action as _, MenuItem, Shortcut, Tx};

use crate::keymap::{OPEN_SETTINGS_KEYS, OpenSettings};
use crate::shell::Shell;

pub const SETTINGS_LABEL: &str = "Settings…";

fn dispatch_open_settings(_: &mut Shell, tx: &mut Tx) {
    tx.dispatch_typed_action::<OpenSettings>();
}

#[must_use]
pub fn settings_item() -> MenuItem<Shell> {
    let item = MenuItem::new(SETTINGS_LABEL, dispatch_open_settings)
        .id(OpenSettings::ID)
        .keys_first();
    match OPEN_SETTINGS_KEYS.parse::<Shortcut>() {
        Ok(shortcut) => item.key_equivalent(shortcut),
        Err(error) => {
            tracing::warn!(%error, shortcut = OPEN_SETTINGS_KEYS, "the settings shortcut could not be parsed");
            item
        }
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::{Action as _, Env, Runtime, Shortcut, Tx, el};

    use super::{OPEN_SETTINGS_KEYS, SETTINGS_LABEL, settings_item};
    use crate::keymap::OpenSettings;
    use crate::shell::{INITIAL_SIZE, app};

    #[test]
    fn the_app_menu_offers_settings() {
        let item = settings_item();
        assert_eq!(SETTINGS_LABEL, "Settings…");
        assert_eq!(item.title(), SETTINGS_LABEL);
        assert_eq!(item.item_id(), OpenSettings::ID);
        assert!(item.is_keys_first());
        let shortcut = OPEN_SETTINGS_KEYS.parse::<Shortcut>().ok();
        assert!(shortcut.is_some());
        assert_eq!(item.key_equivalent_shortcut(), shortcut.as_ref());
    }

    #[test]
    fn choosing_settings_dispatches_its_action() {
        struct Menu {
            shell: Runtime<crate::shell::Shell>,
            opened: usize,
        }
        let state = Menu {
            shell: app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default()),
            opened: 0,
        };
        let mut runtime = Runtime::new(
            state,
            |_, _| {
                el().on_action::<Menu, OpenSettings>(|menu, _| {
                    menu.opened += 1;
                    true
                })
            },
            INITIAL_SIZE,
            Env::default(),
        );
        runtime.frame(0.0);
        runtime.update(|menu, tx: &mut Tx| {
            settings_item().invoke(&mut menu.shell.state, tx);
        });
        runtime.frame(0.0);
        assert_eq!(runtime.state.opened, 1);
    }
}
