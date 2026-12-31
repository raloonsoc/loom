use std::sync::Arc;

use loom_domain::PlaylistId;

use super::{MenuPage, MenuTarget, Subject};
use crate::background::Change;
use crate::shell::Shell;

const LOAD_ALBUM_TRACKS: &str = "loom-menu-album-tracks";

impl Shell {
    pub(super) fn add_to_menu_playlist(&mut self, playlist: PlaylistId) {
        let Some(menu) = self
            .current_menu()
            .filter(|menu| menu.page == MenuPage::Playlists)
        else {
            return;
        };
        let Subject::Music(target) = &menu.subject else {
            return;
        };
        let source = target.source();
        self.close_action_menu();
        self.add_to_playlist(playlist, source);
    }
}

impl Shell {
    pub(in crate::shell) fn play_menu_target(
        &mut self,
        target: MenuTarget,
        command: super::MenuCommand,
    ) {
        use super::MenuCommand;

        let apply: fn(&mut Self, Vec<loom_domain::Track>) = match command {
            MenuCommand::Play => |shell, tracks| shell.play_tracks(tracks, 0),
            MenuCommand::PlayNext => Self::play_next,
            MenuCommand::AddToQueue => Self::add_to_queue,
            _ => return,
        };
        match target {
            MenuTarget::Track { track, .. } => apply(self, vec![*track]),
            MenuTarget::Album(album) => {
                let Some(browser) = self.browser().filter(|browser| browser.player.is_some())
                else {
                    return;
                };
                let (owner, library) = (browser.id, Arc::clone(&browser.library));
                match self.background.run(
                    LOAD_ALBUM_TRACKS,
                    move || library.album(&album.id),
                    move |shell, result, _| {
                        if let Some(browser) = shell.browser_owned_mut(owner) {
                            browser.menu_playback_task = None;
                            match result {
                                Ok(detail) => apply(shell, detail.tracks),
                                Err(error) => {
                                    tracing::warn!(%error, "could not load the album's tracks");
                                }
                            }
                        }
                        Change::Visible
                    },
                ) {
                    Ok(task) => {
                        if let Some(browser) = self.browser_owned_mut(owner) {
                            browser.menu_playback_task = Some(task);
                        }
                    }
                    Err(error) => tracing::warn!(%error, "could not schedule the album load"),
                }
            }
        }
    }
}
