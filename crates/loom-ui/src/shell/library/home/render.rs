use std::collections::HashSet;

use loom_domain::CoverArtId;
use rune::{Cx, El, ScrollSpec, Tx, col, row};

use super::Home;
use super::featured_card::render_featured;
use super::made_for_you::render_made_for_you;
use super::on_this_day::render_on_this_day;
use super::recent::{columns_in, render_recently_played, width_of};
use super::shelves::{DiscoveryShelf, RowContext, render_shelf};
use crate::ActiveTheme;
use crate::CoverArea;
use crate::CoverCache;
use crate::shell::Shell;
use crate::shell::album_tile::{PAGE_PADDING, tile_width};
use crate::shell::chrome::PAGE_BOTTOM;
use crate::shell::library::{Browser, PageId, ViewPage};
use crate::shell::page_heading::{HEADING_BOTTOM, HEADING_TOP, lone_heading};
use crate::visual::{fade_edges, status_text};

const PAGE_ID: &str = "home-page";
pub(super) const LEAD_SECTION_KEY: &str = "home-section-lead";
const LEAD_GAP: f32 = 24.0;
const RECENT_SHARE: f32 = 1.0 / 2.22;
const COLUMNS_BESIDE: u16 = 2;
pub(super) const SECTION_GAP: f32 = 24.0;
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
    page_width: f32,
    theme: &ActiveTheme,
    cx: &Cx<Shell>,
) -> El {
    let home = &browser.home;
    let covers: &CoverCache<Shell> = &browser.covers;
    let ctx = RowContext {
        owner: browser.id,
        theme,
        scale: cx.env().scale,
        cx,
        tile_width: tile_width(page_width),
    };
    let mut sections: Vec<El> = lead(home, covers, &ctx, page_width - 2.0 * PAGE_PADDING)
        .into_iter()
        .collect();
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
    if sections.is_empty() {
        sections.extend(
            home.nothing_to_show()
                .map(|message| status_text(message, &theme.palette, ctx.scale)),
        );
    }
    let greeting = lone_heading(home.today.part.greeting(), &theme.palette, ctx.scale);
    let content = col()
        .key(PAGE_ID)
        .w_full()
        .pt(HEADING_TOP)
        .px(PAGE_PADDING)
        .pb(PAGE_BOTTOM)
        .child(section(GREETING_SECTION_KEY, greeting).mb(HEADING_BOTTOM))
        .child(col().w_full().gap(SECTION_GAP).children(sections));
    let viewport = fade_edges(
        &theme.palette,
        col()
            .w_full()
            .h_full()
            .scroll(ScrollSpec::default())
            .mount_whole()
            .child(content),
    );
    page.scroll.attach(viewport)
}

fn lead(home: &Home, covers: &CoverCache<Shell>, ctx: &RowContext<'_>, width: f32) -> Option<El> {
    let beside = (width - LEAD_GAP) * RECENT_SHARE;
    let fits = beside >= width_of(COLUMNS_BESIDE);
    let featured = render_featured(home, covers, ctx);
    let columns = if fits && featured.is_some() {
        COLUMNS_BESIDE
    } else {
        columns_in(width)
    };
    let recent = render_recently_played(home, covers, ctx, columns);
    if featured.is_none() && recent.is_none() {
        return None;
    }
    let both = featured.is_some() && recent.is_some();
    let featured = featured.map(|featured| section(FEATURED_SECTION_KEY, featured));
    let recent = recent.map(|recent| section(RECENT_SECTION_KEY, recent));
    let lead = if fits && both {
        row()
            .items_start()
            .gap(LEAD_GAP)
            .children(featured.map(|featured| featured.w(width - LEAD_GAP - beside)))
            .children(recent.map(|recent| recent.w(beside)))
    } else {
        col().gap(SECTION_GAP).children(featured).children(recent)
    };
    Some(lead.key(LEAD_SECTION_KEY).w_full())
}
