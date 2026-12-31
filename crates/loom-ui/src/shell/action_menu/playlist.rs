use loom_domain::Playlist;
use rune::Tx;

use super::{MenuCommand, OpenMenu, Subject};
use crate::shell::Shell;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::shell) enum PlaylistPhoto {
    Unsupported,
    Automatic,
    Chosen,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::shell) struct PlaylistTarget {
    pub(in crate::shell) playlist: Playlist,
    pub(in crate::shell) photo: PlaylistPhoto,
}

impl PlaylistTarget {
    pub(super) fn commands(&self) -> Vec<MenuCommand> {
        let photo: &[MenuCommand] = match self.photo {
            PlaylistPhoto::Unsupported => &[],
            PlaylistPhoto::Automatic => &[MenuCommand::ChoosePhoto],
            PlaylistPhoto::Chosen => &[MenuCommand::ChoosePhoto, MenuCommand::RemovePhoto],
        };
        photo
            .iter()
            .copied()
            .chain([MenuCommand::DeletePlaylist])
            .collect()
    }
}

impl Shell {
    pub(in crate::shell) fn open_playlist_menu(
        &mut self,
        target: PlaylistTarget,
        at: (f32, f32),
        tx: &mut Tx,
    ) {
        self.open_menu(Subject::Playlist(Box::new(target)), at, tx);
    }

    pub(super) fn run_playlist_command(
        &mut self,
        menu: &OpenMenu,
        target: &PlaylistTarget,
        command: MenuCommand,
        tx: &mut Tx,
    ) {
        let open = self
            .browser_owned(menu.owner)
            .and_then(|browser| browser.playlist.as_ref())
            .is_some_and(|page| page.playlist == target.playlist.id);
        if !open {
            return;
        }
        match command {
            MenuCommand::ChoosePhoto => {
                Self::choose_playlist_photo(menu.owner, target.playlist.id.clone(), tx);
            }
            MenuCommand::RemovePhoto => self.remove_playlist_photo(),
            MenuCommand::DeletePlaylist => self.set_confirming_delete(true),
            _ => {}
        }
    }
}
