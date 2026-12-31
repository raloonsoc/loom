use std::collections::HashSet;

use loom_domain::CoverArtId;
use rune::{Cx, El, ScrollSpec, Tx, col, text};

use super::featured::render_featured;
use super::made_for_you::render_made_for_you;
use super::on_this_day::render_on_this_day;
use super::recent::render_recently_played;
use super::shelves::{DiscoveryShelf, RowContext, render_shelf};
use crate::ActiveTheme;
use crate::CoverArea;
use crate::CoverCache;
use crate::shell::Shell;
use crate::shell::library::{Browser, PageId, ViewPage};
use crate::theme::gpui_text_style;
use crate::visual::fade_edges;

const PAGE_ID: &str = "home-page";
pub(super) const GREETING_SECTION_KEY: &str = "home-section-greeting";
pub(super) const FEATURED_SECTION_KEY: &str = "home-section-featured";
pub(super) const RECENT_SECTION_KEY: &str = "home-section-recent";
pub(super) const MADE_FOR_YOU_SECTION_KEY: &str = "home-section-made-for-you";
pub(super) const ON_THIS_DAY_SECTION_KEY: &str = "home-section-on-this-day";

pub(super) fn shelf_section_key(shelf: DiscoveryShelf) -> String {
    format!("home-section-{}", shelf.row_id())
}

fn section(key: impl Into<String>, body: El) -> El {
    col().key(key.into()).w_full().child(body)
}
const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const TITLE_SIZE: f32 = 32.0;
const BOLD: f32 = 700.0;
pub(super) const SECTION_GAP: f32 = 32.0;

pub(super) fn cover_scope(
    area_name: &'static str,
    revision: u64,
    owner: PageId,
    ids: HashSet<CoverArtId>,
    container: El,
) -> El {
    let area = CoverArea::owned(area_name, owner.value());
    container
        .key(format!("{area_name}-scope-{revision}"))
        .on_mount(move |shell: &mut Shell, _: &mut Tx| {
            if let Some(browser) = shell.browser_owned_mut(owner) {
                browser.covers.show(area, ids.clone());
            }
        })
        .on_unmount(move |shell: &mut Shell, _: &mut Tx| {
            if let Some(browser) = shell.browser_owned_mut(owner) {
                browser.covers.hide(area);
            }
        })
}

pub(in crate::shell::library) fn home_page(
    browser: &Browser,
    page: &ViewPage,
    theme: &ActiveTheme,
    scale: f32,
    cx: &Cx<Shell>,
) -> El {
    let home = &browser.home;
    let covers: &CoverCache<Shell> = &browser.covers;
    let owner = browser.id;
    let ctx = RowContext {
        owner,
        theme,
        scale,
        cx,
    };
    let greeting = text(home.today.part.greeting())
        .w_full()
        .wrap()
        .font(gpui_text_style(TITLE_SIZE, BOLD, scale))
        .color(theme.palette.text.into());
    let mut sections = vec![section(GREETING_SECTION_KEY, greeting)];
    if let Some(featured) = render_featured(home, covers, owner, theme, scale) {
        sections.push(section(FEATURED_SECTION_KEY, featured));
    }
    if let Some(recent) = render_recently_played(home, covers, owner, theme, scale) {
        sections.push(section(RECENT_SECTION_KEY, recent));
    }
    if let Some(mixes) = render_made_for_you(home, covers, &ctx) {
        sections.push(section(MADE_FOR_YOU_SECTION_KEY, mixes));
    }
    if let Some(day) = render_on_this_day(home, covers, &ctx) {
        sections.push(section(ON_THIS_DAY_SECTION_KEY, day));
    }
    for shelf in DiscoveryShelf::ALL {
        let albums = match shelf.source() {
            Some(kind) => home.shelves.get(&kind),
            None if !home.rediscover.is_empty() => Some(&home.rediscover),
            None => None,
        };
        if let Some(albums) = albums.filter(|albums| !albums.is_empty()) {
            sections.push(section(
                shelf_section_key(shelf),
                render_shelf(shelf, albums, home, covers, &ctx),
            ));
        }
    }
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .pt(PAGE_PADDING)
        .px(PAGE_PADDING)
        .pb(PAGE_BOTTOM_PADDING)
        .gap(SECTION_GAP)
        .children(sections);
    let viewport = fade_edges(
        &theme.palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .fill(theme.palette.page_surface.into())
            .child(content),
    );
    page.scroll.attach(viewport)
}
