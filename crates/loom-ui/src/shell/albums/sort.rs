use loom_domain::AlbumSort;
use rune::{El, Tx};

use super::super::library::AlbumSlot;
use super::super::sort_menu::{self, SortKind};
use super::super::{LibraryView, Shell};
use crate::visual::small_menu_pill;
use crate::{ActiveTheme, IconName};

pub(in crate::shell) const fn label(sort: AlbumSort) -> &'static str {
    match sort {
        AlbumSort::Title => "Title",
        AlbumSort::Artist => "Artist",
        AlbumSort::RecentlyAdded => "Recently added",
        AlbumSort::MostPlayed => "Most played",
        AlbumSort::RecentlyPlayed => "Recently played",
    }
}

pub(super) fn button(sort: AlbumSort, theme: &ActiveTheme, scale: f32) -> El {
    let button = small_menu_pill(
        SortKind::Albums.button_id(),
        IconName::Sort,
        label(sort),
        theme,
        scale,
    );
    sort_menu::opened_by(button, SortKind::Albums)
}

pub(in crate::shell) fn choose(shell: &mut Shell, sort: AlbumSort, tx: &mut Tx) {
    if shell.settings.album_sort == sort {
        return;
    }
    let Some((page, scroll)) = shell
        .shown_albums()
        .map(|page| (page.id, page.scroll.clone()))
    else {
        return;
    };
    let slot = AlbumSlot::View(LibraryView::Albums);
    let Some(browser) = shell.browser_mut() else {
        return;
    };
    let owner = browser.id;
    let Some(list) = browser.album_list_mut(slot, page) else {
        return;
    };
    list.sort(sort);
    browser.sync_decades();
    scroll.reset(tx);
    shell.change_settings(|settings| settings.album_sort = sort);
    shell.start_album_load(owner, slot, page);
}
