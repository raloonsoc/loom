use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{Favorite, Playlist, PlaylistId};
use loom_subsonic::{PlaylistChanges, StarTarget};

use super::{MenuPage, MenuTarget};
use crate::background::{Change, Task};
use crate::shell::Shell;

const LOAD_ALBUM_TRACKS: &str = "loom-menu-album-tracks";
const LOAD_PLAYLISTS: &str = "loom-menu-playlists";
const PROBE_SHARING: &str = "loom-menu-sharing";
const ADD_TRACKS: &str = "loom-menu-add-tracks";
const SET_FAVORITE: &str = "loom-menu-set-favorite";
const FAVORITE_FAILED: &str = "Could not update favorites";
const ADD_FAILED: &str = "Could not add tracks to playlist";

struct FavoriteUpdate {
    confirmed: Favorite,
    desired: Favorite,
    pending: Option<Task>,
}

#[derive(Default)]
pub(in crate::shell) struct MenuLibrary {
    pub(super) sharing: bool,
    pub(super) playlists: Vec<Playlist>,
    favorites: HashMap<StarTarget, FavoriteUpdate>,
    loading: Option<Task>,
    probing: Option<Task>,
}

impl MenuLibrary {
    pub(in crate::shell) fn forget_settled_favorites(&mut self) {
        self.favorites.retain(|_, update| update.pending.is_some());
    }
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

    pub(in crate::shell) fn reload_menu_playlists(&mut self) {
        let Some((owner, library)) = self.browser().map(|b| (b.id, Arc::clone(&b.library))) else {
            return;
        };
        let result = self.background.run(
            LOAD_PLAYLISTS,
            move || library.playlists(),
            move |shell, result, _| {
                let Some(browser) = shell.browser_owned_mut(owner) else {
                    return Change::Silent;
                };
                browser.menu_library.loading = None;
                match result {
                    Ok(playlists) => {
                        let highlighted = shell
                            .action_menu
                            .as_ref()
                            .filter(|menu| menu.page == MenuPage::Playlists)
                            .and_then(|menu| menu.highlighted);
                        let Some(browser) = shell.browser_owned_mut(owner) else {
                            return Change::Silent;
                        };
                        let selected = highlighted
                            .and_then(|index| browser.menu_library.playlists.get(index))
                            .and_then(|prior| {
                                playlists
                                    .iter()
                                    .position(|playlist| playlist.id == prior.id)
                            });
                        browser.menu_library.playlists = playlists;
                        if let Some(menu) = shell
                            .action_menu
                            .as_mut()
                            .filter(|menu| menu.page == MenuPage::Playlists)
                        {
                            menu.highlighted = selected;
                        }
                        Change::Visible
                    }
                    Err(error) => {
                        tracing::warn!(%error, "could not load playlists for the action menu");
                        Change::Silent
                    }
                }
            },
        );
        match result {
            Ok(task) => {
                if let Some(browser) = self.browser_owned_mut(owner) {
                    browser.menu_library.loading = Some(task);
                }
            }
            Err(error) => tracing::warn!(%error, "could not schedule the playlist load"),
        }
    }

    pub(super) fn add_to_menu_playlist(&mut self, playlist: PlaylistId) {
        let Some(menu) = self
            .current_menu()
            .filter(|menu| menu.page == MenuPage::Playlists)
        else {
            return;
        };
        let Some(browser) = self.browser_owned(menu.owner) else {
            return;
        };
        let owner = browser.id;
        let library = Arc::clone(&browser.library);
        let target = menu.target.clone();
        self.close_action_menu();
        let result = self.background.run(
            ADD_TRACKS,
            move || {
                let added = match target {
                    MenuTarget::Track { track, .. } => vec![track.id],
                    MenuTarget::Album(album) => library
                        .album(&album.id)?
                        .tracks
                        .into_iter()
                        .map(|track| track.id)
                        .collect(),
                };
                library.update_playlist(
                    &playlist,
                    &PlaylistChanges {
                        added,
                        ..PlaylistChanges::default()
                    },
                )
            },
            move |shell, result, _| {
                if shell.browser_owned(owner).is_none() {
                    return Change::Silent;
                }
                match result {
                    Ok(()) => shell.reload_menu_playlists(),
                    Err(error) => {
                        tracing::warn!(%error, "the server did not apply the playlist edit");
                        shell.show_notice(ADD_FAILED);
                    }
                }
                Change::Visible
            },
        );
        match result {
            Ok(task) => task.detach(),
            Err(error) => {
                tracing::warn!(%error, "could not schedule the playlist edit");
                self.show_notice(ADD_FAILED);
            }
        }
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
        let (star, current) = (target.star_target(), target.favorite());
        self.toggle_favorite(&star, current);
    }

    pub(in crate::shell) fn toggle_favorite(&mut self, star: &StarTarget, current: Favorite) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let owner = browser.id;
        let update = browser
            .menu_library
            .favorites
            .entry(star.clone())
            .or_insert_with(|| FavoriteUpdate {
                confirmed: current,
                desired: current,
                pending: None,
            });
        update.desired = !update.desired;
        if update.pending.is_none() {
            self.send_favorite(owner, star.clone());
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
