use std::sync::Arc;

use loom_domain::{PlaylistId, PlaylistSort};
use rune::El;

use crate::shell::Shell;
use crate::shell::sort_menu::{self, SortKind};
use crate::visual::menu_pill;
use crate::{ActiveTheme, IconName, PlaylistSorts};

pub(in crate::shell) const fn label(sort: PlaylistSort) -> &'static str {
    match sort {
        PlaylistSort::PlaylistOrder => "Playlist order",
        PlaylistSort::NewestFirst => "Newest first",
    }
}

pub(super) fn button(sort: PlaylistSort, theme: &ActiveTheme, scale: f32) -> El {
    let button = menu_pill(
        SortKind::Playlist.button_id(),
        IconName::Sort,
        label(sort),
        theme,
        scale,
    );
    sort_menu::opened_by(button, SortKind::Playlist)
}

pub(in crate::shell) fn saved(sorts: &dyn PlaylistSorts, playlist: &PlaylistId) -> PlaylistSort {
    sorts
        .load(playlist)
        .inspect_err(|error| tracing::warn!(%error, "could not read the order of a playlist"))
        .unwrap_or_default()
}

impl Shell {
    pub(in crate::shell) fn sort_open_playlist(&mut self, sort: PlaylistSort) {
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let Some(page) = browser
            .playlist
            .as_mut()
            .filter(|page| page.tracks.order() != sort)
        else {
            return;
        };
        page.tracks.show_in(sort);
        let playlist = page.playlist.clone();
        browser.known.keep_order(&playlist, sort);
        self.save_playlist_sort(playlist, sort);
    }

    pub(in crate::shell) fn save_playlist_sort(&self, playlist: PlaylistId, sort: PlaylistSort) {
        let Some(sorts) = self
            .browser()
            .map(|browser| Arc::clone(&browser.playlist_sorts))
        else {
            return;
        };
        self.saves.push(move || {
            if let Err(error) = sorts.save(&playlist, sort) {
                tracing::warn!(%error, "could not save the order of a playlist");
            }
        });
    }
}
