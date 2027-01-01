use std::collections::HashMap;
use std::sync::Arc;

use loom_domain::{AlbumDetail, Favorite, Rating};
use loom_subsonic::StarTarget;

use super::Shell;
use super::action_menu::MenuTarget;
use super::action_menu::{FAVORITE_LABEL, UNFAVORITE_LABEL};
use super::library::PageId;
use crate::background::{Change, Task};
use crate::{ActiveTheme, IconName, Rgba};

pub(in crate::shell) const SET_FAVORITE_TASK: &str = "loom-menu-set-favorite";
pub(in crate::shell) const SET_RATING_TASK: &str = "loom-set-rating";
const FAVORITE_FAILED: &str = "Could not update favorites";
const RATING_FAILED: &str = "Could not update ratings";

struct SyncEntry<T> {
    confirmed: T,
    desired: T,
    pending: Option<Task>,
}

#[derive(Default)]
pub(in crate::shell) struct AnnotationSync {
    favorites: HashMap<StarTarget, SyncEntry<Favorite>>,
    ratings: HashMap<StarTarget, SyncEntry<Rating>>,
}

pub(super) fn favorite_label(favorite: Favorite) -> &'static str {
    match favorite {
        Favorite::Starred => UNFAVORITE_LABEL,
        Favorite::Unstarred => FAVORITE_LABEL,
    }
}

#[must_use]
pub(in crate::shell) const fn heart_icon(favorite: Favorite) -> IconName {
    match favorite {
        Favorite::Starred => IconName::HeartFilled,
        Favorite::Unstarred => IconName::Heart,
    }
}

#[must_use]
pub(in crate::shell) fn heart_color(favorite: Favorite, theme: &ActiveTheme) -> Rgba {
    match favorite {
        Favorite::Starred => theme.palette.playing_accent,
        Favorite::Unstarred => theme.outline_button_colors().label,
    }
}

impl AnnotationSync {
    pub(in crate::shell) fn favorite_for(
        &self,
        target: &StarTarget,
        fallback: Favorite,
    ) -> Favorite {
        self.favorites
            .get(target)
            .map_or(fallback, |update| update.desired)
    }

    pub(in crate::shell) fn rating_for(&self, target: &StarTarget, fallback: Rating) -> Rating {
        self.ratings
            .get(target)
            .map_or(fallback, |update| update.desired)
    }

    pub(in crate::shell) fn reconcile_detail(&mut self, detail: &AlbumDetail) -> Change {
        let album = StarTarget::Album(detail.album.id.clone());
        let mut changes = vec![
            self.reconcile_favorite(&album, detail.album.favorite),
            self.reconcile_rating(&album, detail.album.rating),
        ];
        for track in &detail.tracks {
            let target = StarTarget::Track(track.id.clone());
            changes.push(self.reconcile_favorite(&target, track.favorite));
            changes.push(self.reconcile_rating(&target, track.rating));
        }
        Change::of(&changes)
    }

    pub(in crate::shell) fn forget_settled_favorite(&mut self, target: &StarTarget) -> Change {
        if self
            .favorites
            .get(target)
            .is_none_or(|update| update.pending.is_some())
        {
            return Change::Silent;
        }
        self.favorites.remove(target);
        Change::Visible
    }

    pub(in crate::shell) fn reconcile_favorite(
        &mut self,
        target: &StarTarget,
        favorite: Favorite,
    ) -> Change {
        reconcile(&mut self.favorites, target, favorite)
    }

    fn reconcile_rating(&mut self, target: &StarTarget, rating: Rating) -> Change {
        reconcile(&mut self.ratings, target, rating)
    }
}

fn reconcile<T: Copy + PartialEq>(
    updates: &mut HashMap<StarTarget, SyncEntry<T>>,
    target: &StarTarget,
    value: T,
) -> Change {
    let Some(update) = updates.get_mut(target) else {
        return Change::Silent;
    };
    update.confirmed = value;
    if update.pending.is_some() || update.desired == value {
        return Change::Silent;
    }
    update.desired = value;
    Change::Visible
}

impl Shell {
    #[must_use]
    pub fn menu_favorite(&self, target: &MenuTarget) -> Favorite {
        self.favorite_for(&target.star_target(), target.favorite())
    }

    #[must_use]
    pub(in crate::shell) fn favorite_for(
        &self,
        target: &StarTarget,
        fallback: Favorite,
    ) -> Favorite {
        self.browser().map_or(fallback, |browser| {
            browser.annotations.favorite_for(target, fallback)
        })
    }

    pub(in crate::shell) fn toggle_menu_favorite(&mut self, target: &MenuTarget) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let star = target.star_target();
        self.toggle_favorite(owner, &star, target.favorite());
    }

    pub(in crate::shell) fn toggle_favorite(
        &mut self,
        owner: PageId,
        target: &StarTarget,
        fallback: Favorite,
    ) {
        let Some((desired, should_send)) = self.browser_owned_mut(owner).map(|browser| {
            let update = browser
                .annotations
                .favorites
                .entry(target.clone())
                .or_insert_with(|| SyncEntry {
                    confirmed: fallback,
                    desired: fallback,
                    pending: None,
                });
            update.desired = match update.desired {
                Favorite::Starred => Favorite::Unstarred,
                Favorite::Unstarred => Favorite::Starred,
            };
            (update.desired, update.pending.is_none())
        }) else {
            return;
        };
        if should_send {
            self.send_favorite(owner, target.clone());
        }
        if desired == Favorite::Unstarred
            && self.favorite_for(target, Favorite::Unstarred) == Favorite::Unstarred
        {
            self.apply_favorite_change(target, Favorite::Unstarred);
        }
    }

    pub(in crate::shell) fn set_rating(
        &mut self,
        owner: PageId,
        target: StarTarget,
        fallback: Rating,
        rating: Rating,
    ) {
        let should_send = {
            let Some(browser) = self.browser_owned_mut(owner) else {
                return;
            };
            let update = browser
                .annotations
                .ratings
                .entry(target.clone())
                .or_insert_with(|| SyncEntry {
                    confirmed: fallback,
                    desired: fallback,
                    pending: None,
                });
            update.desired = rating;
            update.pending.is_none()
        };
        if should_send {
            self.send_rating(owner, target);
        }
    }

    fn send_favorite(&mut self, owner: PageId, star: StarTarget) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let Some(update) = browser.annotations.favorites.get(&star) else {
            return;
        };
        if update.desired == update.confirmed {
            return;
        }
        let favorite = update.desired;
        let library = Arc::clone(&browser.library);
        let kept = browser.kept.clone();
        let request = star.clone();
        let reply = star.clone();
        let result = self.background.run(
            SET_FAVORITE_TASK,
            move || {
                library
                    .set_favorite(&request, favorite)
                    .inspect(|()| kept.keep_favorite(&request, favorite))
            },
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
                    .and_then(|browser| browser.annotations.favorites.get_mut(&star))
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
        owner: PageId,
        star: StarTarget,
        favorite: Favorite,
        accepted: bool,
    ) -> Change {
        let (restored, settled) = {
            let Some(update) = self
                .browser_owned_mut(owner)
                .and_then(|browser| browser.annotations.favorites.get_mut(&star))
            else {
                return Change::Silent;
            };
            update.pending = None;
            if accepted {
                update.confirmed = favorite;
                let settled = update.desired == update.confirmed;
                (None, settled)
            } else {
                update.desired = update.confirmed;
                (Some(update.confirmed), false)
            }
        };
        if accepted {
            if let Some(browser) = self.browser_owned_mut(owner) {
                browser.known.keep_favorite(&star, favorite);
            }
            self.send_favorite(owner, star);
            if settled && favorite == Favorite::Starred {
                self.reload_favorites();
            }
            return Change::Visible;
        }
        if let Some(confirmed) = restored {
            self.apply_favorite_change(&star, confirmed);
        }
        self.show_notice(FAVORITE_FAILED);
        Change::Visible
    }

    fn send_rating(&mut self, owner: PageId, star: StarTarget) {
        let Some(browser) = self.browser_owned(owner) else {
            return;
        };
        let Some(update) = browser.annotations.ratings.get(&star) else {
            return;
        };
        if update.desired == update.confirmed {
            return;
        }
        let rating = update.desired;
        let library = Arc::clone(&browser.library);
        let kept = browser.kept.clone();
        let request = star.clone();
        let reply = star.clone();
        let result = self.background.run(
            SET_RATING_TASK,
            move || {
                library
                    .set_rating(&request, rating)
                    .inspect(|()| kept.keep_rating(&request, rating))
            },
            move |shell, result, _| {
                if let Err(error) = &result {
                    tracing::warn!(%error, "the server did not record the rating");
                }
                shell.finish_rating(owner, reply, rating, result.is_ok())
            },
        );
        match result {
            Ok(task) => {
                if let Some(update) = self
                    .browser_owned_mut(owner)
                    .and_then(|browser| browser.annotations.ratings.get_mut(&star))
                {
                    update.pending = Some(task);
                }
            }
            Err(error) => {
                tracing::warn!(%error, "could not schedule the rating update");
                self.finish_rating(owner, star, rating, false);
            }
        }
    }

    fn finish_rating(
        &mut self,
        owner: PageId,
        star: StarTarget,
        rating: Rating,
        accepted: bool,
    ) -> Change {
        {
            let Some(update) = self
                .browser_owned_mut(owner)
                .and_then(|browser| browser.annotations.ratings.get_mut(&star))
            else {
                return Change::Silent;
            };
            update.pending = None;
            if accepted {
                update.confirmed = rating;
            } else {
                update.desired = update.confirmed;
            }
        }
        if accepted {
            self.send_rating(owner, star);
        } else {
            self.show_notice(RATING_FAILED);
        }
        Change::Visible
    }
}

#[cfg(test)]
mod tests;
