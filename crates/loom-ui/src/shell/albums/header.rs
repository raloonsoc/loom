use rune::{El, row};

use super::super::library::{AlbumList, AlbumLoad, AlbumSlot};
use super::super::page_heading::heading;
use super::{Listing, Shell, shuffle, sort};
use crate::ActiveTheme;

const HEADING_GAP: f32 = 20.0;
const ACTIONS_GAP: f32 = 8.0;
const LOADING: &str = "Loading albums…";
const FAILED: &str = "Couldn't load the albums from the server.";

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, shown: Listing<'_>, scale: f32) -> El {
    let actions = (shown.slot != AlbumSlot::Filtered).then(|| {
        row()
            .gap(ACTIONS_GAP)
            .shrink_by(0.0)
            .items_center()
            .child(shuffle::button(theme, scale))
            .child(sort::button(shell.settings.album_sort, theme, scale))
    });
    row()
        .w_full()
        .items_end()
        .justify_between()
        .gap(HEADING_GAP)
        .child(heading(
            shown.title,
            summary(shown.list),
            &theme.palette,
            scale,
        ))
        .children(actions)
}

fn summary(list: &AlbumList) -> &str {
    match list.load {
        AlbumLoad::Failed => FAILED,
        AlbumLoad::Loading if list.albums.is_empty() => LOADING,
        AlbumLoad::Loading | AlbumLoad::Complete => &list.count_label,
    }
}
