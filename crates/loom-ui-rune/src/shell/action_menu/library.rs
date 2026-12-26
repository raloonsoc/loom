use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{Favorite, PlaylistId};
use loom_subsonic::StarTarget;

use super::{MenuPage, MenuTarget};
use crate::background::{Change, Task};
use crate::shell::Shell;

const PROBE_SHARING: &str = "loom-menu-sharing";
const SET_FAVORITE: &str = "loom-menu-set-favorite";
const FAVORITE_FAILED: &str = "Could not update favorites";

struct FavoriteUpdate {
    confirmed: Favorite,
    desired: Favorite,
    pending: Option<Task>,
}

#[derive(Default)]
pub(in crate::shell) struct MenuLibrary {
    pub(super) sharing: bool,
    favorites: HashMap<StarTarget, FavoriteUpdate>,
    probing: Option<Task>,
}

impl Shell {
    pub(in crate::shell) fn probe_menu_sharing(&mut self) {
        let Some((owner, library)) = self.browser().map(|b| (b.id, Arc::clone(&b.library))) else {
            return;
        };
        let result = self.background.run(
            PROBE_SHARING,
            move || library.shares(),
            move |shell, result, _| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.menu_library.probing = None;
                browser.menu_library.sharing = result.is_ok();
                Change::Visible
            },
        );
        match result {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.menu_library.probing = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not check sharing support"),
        }
    }

    pub(super) fn add_to_menu_playlist(&mut self, playlist: PlaylistId) {
        let Some(menu) = self
            .current_menu()
            .filter(|menu| menu.page == MenuPage::Playlists)
        else {
            return;
        };
        let source = menu.target.source();
        self.close_action_menu();
        self.add_to_playlist(playlist, source);
    }

    #[must_use]
    pub fn menu_favorite(&self, target: &MenuTarget) -> Favorite {
        self.favorite_for(&target.star_target(), target.favorite())
    }

    pub(in crate::shell) fn favorite_for(
        &self,
        target: &StarTarget,
        fallback: Favorite,
    ) -> Favorite {
        self.browser()
            .and_then(|browser| browser.menu_library.favorites.get(target))
            .map_or(fallback, |update| update.desired)
    }

    pub(in crate::shell) fn toggle_menu_favorite(&mut self, target: &MenuTarget) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let owner = browser.id;
        let star = target.star_target();
        let update = browser
            .menu_library
            .favorites
            .entry(star.clone())
            .or_insert_with(|| FavoriteUpdate {
                confirmed: target.favorite(),
                desired: target.favorite(),
                pending: None,
            });
        update.desired = !update.desired;
        if update.pending.is_none() {
            self.send_favorite(owner, star);
        }
    }

    fn send_favorite(&mut self, owner: super::PageId, star: StarTarget) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let Some(update) = browser.menu_library.favorites.get(&star) else {
            return;
        };
        if update.desired == update.confirmed {
            return;
        }
        let favorite = update.desired;
        let library = Arc::clone(&browser.library);
        let request = star.clone();
        let reply = star.clone();
        let result = self.background.run(
            SET_FAVORITE,
            move || library.set_favorite(&request, favorite),
            move |shell, result, _| {
                if let Err(error) = &result {
                    tracing::warn!(%error, "the server did not record the favorite");
                }
                shell.finish_favorite(owner, reply, favorite, result.is_ok())
            },
        );
        match result {
            Ok(task) => {
                if let Some(update) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.menu_library.favorites.get_mut(&star))
                {
                    update.pending = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the favorite update");
                self.finish_favorite(owner, star, favorite, false);
            }
        }
    }

    fn finish_favorite(
        &mut self,
        owner: super::PageId,
        star: StarTarget,
        favorite: Favorite,
        accepted: bool,
    ) -> Change {
        let Some(update) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.menu_library.favorites.get_mut(&star))
        else {
            return Change::Silent;
        };
        update.pending = None;
        if accepted {
            update.confirmed = favorite;
            self.send_favorite(owner, star);
        } else {
            update.desired = update.confirmed;
            self.show_notice(FAVORITE_FAILED);
        }
        Change::Visible
    }
}

impl Shell {
    pub(super) fn play_menu_target(&mut self, target: MenuTarget, command: super::MenuCommand) {
        use super::MenuCommand;

        let apply: fn(&mut Self, Vec<loom_domain::Track>) = match command {
            MenuCommand::Play => |shell, tracks| shell.play_tracks(tracks, 0),
            MenuCommand::PlayNext => Self::play_tracks_next,
            MenuCommand::AddToQueue => Self::add_tracks_to_queue,
            _ => return,
        };
        match target {
            MenuTarget::Track { track, .. } => apply(self, vec![*track]),
            MenuTarget::Album(album) => {
                let Some(browser) = self.browser().filter(|browser| browser.playback.is_some())
                else {
                    return;
                };
                let (owner, library) = (browser.id, Arc::clone(&browser.library));
                match self.background.run(
                    "loom-menu-album-tracks",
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
