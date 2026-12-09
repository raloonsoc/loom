use gpui_kit::{App, Menu, MenuItem, SystemMenuType};

use crate::keymap::{OpenSettings, Quit};

const APP_MENU_NAME: &str = "Loom";
const SETTINGS_LABEL: &str = "Settings…";
const SERVICES_LABEL: &str = "Services";
const QUIT_LABEL: &str = "Quit Loom";

pub fn set_app_menus(cx: &mut App) {
    cx.set_menus([Menu::new(APP_MENU_NAME).items([
        MenuItem::action(SETTINGS_LABEL, OpenSettings),
        MenuItem::separator(),
        MenuItem::os_submenu(SERVICES_LABEL, SystemMenuType::Services),
        MenuItem::separator(),
        MenuItem::action(QUIT_LABEL, Quit),
    ])]);
}

#[cfg(test)]
mod tests {
    use gpui_kit::{OwnedMenuItem, TestAppContext};

    use super::{APP_MENU_NAME, QUIT_LABEL, set_app_menus};
    use crate::keymap::Quit;

    #[gpui_kit::test]
    fn the_app_menu_offers_quit_loom(cx: &mut TestAppContext) {
        cx.update(set_app_menus);

        let quits = cx
            .update(|cx| cx.get_menus())
            .unwrap_or_default()
            .into_iter()
            .filter(|menu| menu.name.as_ref() == APP_MENU_NAME)
            .flat_map(|menu| menu.items)
            .any(|item| {
                matches!(
                    item,
                    OwnedMenuItem::Action { name, action, .. }
                        if name == QUIT_LABEL && action.partial_eq(&Quit)
                )
            });

        assert!(quits);
    }
}
