use gpui_kit::{
    AnyElement, Context, Entity, FontWeight, InteractiveElement, IntoElement, ParentElement,
    ScrollHandle, StatefulInteractiveElement, Styled, TestSupportExt, div, px,
};
use loom_domain::{Album, AlbumSort, HomeShelf};

use super::HomePage;
use super::row_arrows::render_row_arrows;
use crate::app_shell::action_menu::ActionMenu;
use crate::app_shell::album_grid::COLUMN_GAP;
use crate::app_shell::album_tile::{AlbumSubtitle, album_tiles};
use crate::app_shell::cover_cache::CoverCache;
use crate::theme::palette;

const SEE_ALL_LABEL: &str = "See all";
pub(super) const TILE_WIDTH: f32 = 168.0;
const HEADING_SIZE: f32 = 18.0;
const SEE_ALL_SIZE: f32 = 13.0;
const HEADING_GAP: f32 = 12.0;
const HEADER_ACTIONS_GAP: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app_shell) enum SeeAll {
    Albums(AlbumSort),
    Favorites,
}

const FIXED_ROWS: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HomeRow {
    MadeForYou,
    OnThisDay,
    Shelf(DiscoveryShelf),
}

impl HomeRow {
    pub(super) const COUNT: usize = FIXED_ROWS + DiscoveryShelf::ALL.len();

    #[cfg(test)]
    pub(super) fn all() -> impl Iterator<Item = Self> {
        [Self::MadeForYou, Self::OnThisDay]
            .into_iter()
            .chain(DiscoveryShelf::ALL.map(Self::Shelf))
    }

    pub(super) const fn index(self) -> usize {
        match self {
            Self::MadeForYou => 0,
            Self::OnThisDay => 1,
            Self::Shelf(discovery) => FIXED_ROWS + discovery as usize,
        }
    }

    pub(super) const fn row_id(self) -> &'static str {
        match self {
            Self::MadeForYou => "home-row-made-for-you",
            Self::OnThisDay => "home-row-on-this-day",
            Self::Shelf(discovery) => discovery.row_id(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DiscoveryShelf {
    RecentlyAdded,
    MostPlayed,
    Rediscover,
    RandomPicks,
}

impl DiscoveryShelf {
    pub(super) const ALL: [Self; 4] = [
        Self::RecentlyAdded,
        Self::MostPlayed,
        Self::Rediscover,
        Self::RandomPicks,
    ];

    const fn heading(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "Recently added",
            Self::MostPlayed => "Most played",
            Self::Rediscover => "Rediscover",
            Self::RandomPicks => "Random picks",
        }
    }

    pub(in crate::app_shell) const fn tile_prefix(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "home-recently-added",
            Self::MostPlayed => "home-most-played",
            Self::Rediscover => "home-rediscover",
            Self::RandomPicks => "home-random-picks",
        }
    }

    pub(in crate::app_shell) const fn see_all_id(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "home-see-all-recently-added",
            Self::MostPlayed => "home-see-all-most-played",
            Self::Rediscover => "home-see-all-rediscover",
            Self::RandomPicks => "home-see-all-random-picks",
        }
    }

    const fn row_id(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "home-row-recently-added",
            Self::MostPlayed => "home-row-most-played",
            Self::Rediscover => "home-row-rediscover",
            Self::RandomPicks => "home-row-random-picks",
        }
    }

    pub(super) const fn source(self) -> Option<HomeShelf> {
        match self {
            Self::RecentlyAdded => Some(HomeShelf::RecentlyAdded),
            Self::MostPlayed => Some(HomeShelf::MostPlayed),
            Self::Rediscover => None,
            Self::RandomPicks => Some(HomeShelf::Random),
        }
    }

    const fn see_all(self) -> Option<SeeAll> {
        match self {
            Self::RecentlyAdded => Some(SeeAll::Albums(AlbumSort::RecentlyAdded)),
            Self::MostPlayed => Some(SeeAll::Albums(AlbumSort::MostPlayed)),
            Self::Rediscover => Some(SeeAll::Favorites),
            Self::RandomPicks => None,
        }
    }
}

pub(super) fn render_shelf(
    shelf: DiscoveryShelf,
    albums: &[Album],
    covers: &Entity<CoverCache>,
    menu: &Entity<ActionMenu>,
    scroll: &ScrollHandle,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let tiles = album_tiles(
        shelf.tile_prefix(),
        albums,
        AlbumSubtitle::Artist,
        covers,
        Some(menu),
        px(TILE_WIDTH),
        cx,
    );
    let see_all = shelf.see_all().map(|target| (shelf.see_all_id(), target));
    render_row(
        shelf.heading(),
        see_all,
        HomeRow::Shelf(shelf),
        scroll,
        tiles,
        cx,
    )
}

pub(super) fn render_row(
    heading: &'static str,
    see_all: Option<(&'static str, SeeAll)>,
    row: HomeRow,
    scroll: &ScrollHandle,
    tiles: Vec<AnyElement>,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let header = div().flex().items_center().justify_between().child(
        div()
            .text_size(px(HEADING_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .child(heading),
    );
    let see_all = see_all.map(|(see_all_id, target)| {
        div()
            .id(see_all_id)
            .test_support()
            .cursor_pointer()
            .text_size(px(SEE_ALL_SIZE))
            .text_color(palette(cx).muted_text)
            .hover(|link| link.text_color(palette(cx).text))
            .on_click(cx.listener(move |_, _, _, cx| cx.emit(target)))
            .child(SEE_ALL_LABEL)
    });
    let header = header.child(
        div()
            .flex()
            .items_center()
            .gap(px(HEADER_ACTIONS_GAP))
            .children(see_all)
            .child(render_row_arrows(row, scroll, cx)),
    );
    div()
        .flex()
        .flex_col()
        .gap(px(HEADING_GAP))
        .child(header)
        .child(
            div()
                .id(row.row_id())
                .w_full()
                .min_w_0()
                .overflow_x_scroll()
                .restrict_scroll_to_axis()
                .track_scroll(scroll)
                .on_scroll(cx.listener(|_, _, _, cx| cx.notify()))
                .flex()
                .gap(px(COLUMN_GAP))
                .children(tiles),
        )
        .into_any_element()
}
