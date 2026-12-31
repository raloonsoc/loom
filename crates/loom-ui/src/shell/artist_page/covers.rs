use std::collections::HashSet;

use loom_domain::CoverArtId;
use rune::El;

use crate::CoverArea;
use crate::shell::Shell;
use crate::shell::library::PageId;

pub(super) const PORTRAIT_AREA: &str = "artist-portrait";
pub(super) const ALBUMS_AREA: &str = "artist-page-albums";
pub(super) const SINGLES_AREA: &str = "artist-page-singles";
pub(super) const SIMILAR_AREA: &str = "artist-page-similar";

pub(super) fn show_large(
    el: El,
    page: PageId,
    ids: HashSet<CoverArtId>,
    large: Option<CoverArtId>,
    revision: u64,
) -> El {
    let picture = large.as_ref().map_or("", AsRef::as_ref);
    let key = format!("{PORTRAIT_AREA}-{revision}-{picture}");
    shown_while_mounted(el.key(key), PORTRAIT_AREA, page, ids, large)
}

pub(super) fn show(
    el: El,
    name: &'static str,
    page: PageId,
    ids: HashSet<CoverArtId>,
    revision: u64,
) -> El {
    shown_while_mounted(el.key(format!("{name}-{revision}")), name, page, ids, None)
}

fn shown_while_mounted(
    el: El,
    name: &'static str,
    page: PageId,
    ids: HashSet<CoverArtId>,
    large: Option<CoverArtId>,
) -> El {
    el.on_mount(move |shell: &mut Shell, _| {
        if shell.shown_page_id() != Some(page) {
            return;
        }
        let Some(browser) = shell.browser_mut() else {
            return;
        };
        let area = CoverArea::owned(name, page.value());
        if ids.is_empty() {
            browser.covers.hide(area);
        } else {
            browser
                .covers
                .show_with_large(area, ids.clone(), large.as_ref());
        }
    })
}

pub(super) fn hide(shell: &mut Shell, name: &'static str, page: PageId) {
    if let Some(browser) = shell.browser_mut() {
        browser.covers.hide(CoverArea::owned(name, page.value()));
    }
}
