use rune::{Key, KeyEvent, Mods, Tx};

use super::MenuPage;
use super::view::{COMMAND_PREFIX, PLAYLIST_PREFIX};
use crate::shell::Shell;

pub(super) fn menu_keys(shell: &mut Shell, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(menu) = shell.current_menu() else {
        return false;
    };
    let Some(browser) = shell.browser_owned(menu.owner) else {
        return false;
    };
    if event.mods != Mods::NONE {
        return event.key == Key::Tab;
    }
    let commands = menu.subject.commands(browser.extras.shares.available());
    let playlists = &browser.playlists.entries;
    let (prefix, length) = match menu.page {
        MenuPage::Actions => (COMMAND_PREFIX, commands.len()),
        MenuPage::Playlists => (PLAYLIST_PREFIX, playlists.len()),
    };
    match &event.key {
        Key::Escape | Key::Left => shell.menu_back(),
        Key::Up | Key::Down => {
            let down = event.key == Key::Down;
            if let Some(last) = length.checked_sub(1) {
                let next = match menu.highlighted {
                    Some(current) if down => current.saturating_add(1).min(last),
                    Some(current) => current.saturating_sub(1),
                    None if down => 0,
                    None => last,
                };
                if let Some(menu) = &mut shell.action_menu {
                    menu.highlighted = Some(next);
                }
                tx.scroll_into_view(format!("{prefix}-{next}"));
            }
        }
        Key::Enter => {
            if let Some(index) = menu.highlighted {
                match menu.page {
                    MenuPage::Actions => {
                        if let Some(command) = commands.get(index) {
                            shell.run_menu_command(*command, tx);
                        }
                    }
                    MenuPage::Playlists => {
                        if let Some(playlist) = playlists.get(index) {
                            shell.add_to_menu_playlist(playlist.id.clone());
                        }
                    }
                }
            }
        }
        Key::Text(letter) => {
            let Some(command) = commands.iter().find(|command| command.key().keys == letter) else {
                return false;
            };
            shell.run_menu_command(*command, tx);
        }
        Key::Backspace => {
            if let Some(command) = commands.iter().find(|command| command.is_destructive()) {
                shell.run_menu_command(*command, tx);
            }
        }
        Key::Tab => {}
        _ => return false,
    }
    true
}
