use std::borrow::Cow;
use std::collections::HashSet;

use loom_domain::{Album, AlbumSort, CoverArtId, HomeShelf};
use rune::{Cursor, Cx, El, Image, ScrollPos, Spring, Tx, col, row, text};

use super::Home;
use super::render::cover_scope;
use super::row_arrows::{Direction, RowMetrics, can_page, render_row_arrows};
use crate::shell::Shell;
use crate::shell::action_menu::MenuTarget;
use crate::shell::album_tile::{AlbumSubtitle, COLUMN_GAP, Tile, TileStyle};
use crate::shell::cover_flight::CoverFlight;
use crate::shell::library::PageId;
use crate::theme::{gpui_scaled_text_style, gpui_text_style};
use crate::visual::fade_edges;
use crate::{ActiveTheme, CoverCache, Palette};

pub(super) const SEE_ALL_LABEL: &str = "See all";
pub(super) const HEADING_LINE: f32 = 26.0;
const HEADING_SIZE: f32 = 20.0;
const HEADING_WEIGHT: f32 = 700.0;
const HEADING_TRACKING: f32 = -0.015;
const HEADER_HEIGHT: f32 = 32.0;
const SEE_ALL_SIZE: f32 = 13.0;
const REGULAR: f32 = 400.0;
const HEADING_GAP: f32 = 12.0;
const NON_SHELF_ROWS: usize = 2;
const HEADER_ACTIONS_GAP: f32 = 12.0;
const ZERO: f32 = 0.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SeeAll {
    Albums(AlbumSort),
    Favorites,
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

    pub(super) const fn heading(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "Recently added",
            Self::MostPlayed => "Most played",
            Self::Rediscover => "Rediscover",
            Self::RandomPicks => "Random picks",
        }
    }

    pub(super) const fn tile_prefix(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "home-recently-added",
            Self::MostPlayed => "home-most-played",
            Self::Rediscover => "home-rediscover",
            Self::RandomPicks => "home-random-picks",
        }
    }

    pub(super) const fn see_all_id(self) -> &'static str {
        match self {
            Self::RecentlyAdded => "home-see-all-recently-added",
            Self::MostPlayed => "home-see-all-most-played",
            Self::Rediscover => "home-see-all-rediscover",
            Self::RandomPicks => "home-see-all-random-picks",
        }
    }

    pub(super) const fn row_id(self) -> &'static str {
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

    pub(super) const fn see_all(self) -> Option<SeeAll> {
        match self {
            Self::RecentlyAdded => Some(SeeAll::Albums(AlbumSort::RecentlyAdded)),
            Self::MostPlayed => Some(SeeAll::Albums(AlbumSort::MostPlayed)),
            Self::Rediscover => Some(SeeAll::Favorites),
            Self::RandomPicks => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum HomeRow {
    MadeForYou,
    OnThisDay,
    Shelf(DiscoveryShelf),
}

impl HomeRow {
    pub(super) const COUNT: usize = NON_SHELF_ROWS + DiscoveryShelf::ALL.len();

    pub(super) const fn index(self) -> usize {
        match self {
            Self::MadeForYou => 0,
            Self::OnThisDay => 1,
            Self::Shelf(discovery) => NON_SHELF_ROWS + discovery as usize,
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

pub(super) struct RowContext<'a> {
    pub(super) owner: PageId,
    pub(super) theme: &'a ActiveTheme,
    pub(super) scale: f32,
    pub(super) cx: &'a Cx<Shell>,
    pub(super) tile_width: f32,
}

impl RowContext<'_> {
    pub(super) fn tiles(&self) -> TileStyle {
        TileStyle {
            palette: self.theme.palette,
            scale: self.scale,
            reduced_motion: self.cx.is_reduced_motion(),
        }
    }
}

pub(super) fn row_heading(heading: &'static str, palette: &Palette, scale: f32) -> El {
    let style = gpui_scaled_text_style(
        HEADING_SIZE,
        HEADING_WEIGHT,
        HEADING_LINE / HEADING_SIZE,
        scale,
    )
    .tracking(HEADING_SIZE * HEADING_TRACKING);
    text(heading).wrap().font(style).color(palette.text.into())
}

pub(super) struct RowArgs {
    pub(super) row: HomeRow,
    pub(super) heading: &'static str,
    pub(super) see_all: Option<(&'static str, SeeAll)>,
    pub(super) covers: &'static str,
    pub(super) revision: u64,
    pub(super) ids: HashSet<CoverArtId>,
    pub(super) body: El,
}

pub(super) fn render_row(args: RowArgs, metrics: RowMetrics, ctx: &RowContext<'_>) -> El {
    let palette = &ctx.theme.palette;
    let mut header_actions = row().items_center().gap(HEADER_ACTIONS_GAP).shrink_by(ZERO);
    if let Some((see_all_id, target)) = args.see_all {
        header_actions = header_actions.child(
            row()
                .key(see_all_id)
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .hover_group_pointer()
                .focusable(false)
                .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.see_all_home(target, tx))
                .child(
                    text(SEE_ALL_LABEL)
                        .font(gpui_text_style(SEE_ALL_SIZE, REGULAR, ctx.scale))
                        .color(palette.muted_text.into())
                        .group_color(palette.text.into()),
                ),
        );
    }
    header_actions = header_actions.child(render_row_arrows(args.row, metrics, ctx.theme));
    let header = row()
        .w_full()
        .min_h(HEADER_HEIGHT)
        .items_center()
        .justify_between()
        .child(row_heading(args.heading, palette, ctx.scale))
        .child(header_actions);

    let row_id = args.row.row_id();
    let index = args.row.index();
    let owner = ctx.owner;
    let saved_x = metrics.offset;
    let viewport = fade_edges(
        &ctx.theme.palette,
        row()
            .key(row_id)
            .w_full()
            .min_w(ZERO)
            .scroll_x()
            .on_scroll_offset_state::<Shell>(
                move |shell: &mut Shell, pos: ScrollPos, tx: &mut Tx| {
                    let next = RowMetrics {
                        offset: pos.offset[0],
                        max: pos.max[0],
                        width: pos.viewport[0],
                    };
                    let arrows_changed = [Direction::Previous, Direction::Next]
                        .into_iter()
                        .any(|direction| can_page(direction, metrics) != can_page(direction, next));
                    if let Some(browser) = shell.browser_owned_mut(owner) {
                        browser.home.row_metrics[index] = next;
                    }
                    if !arrows_changed {
                        tx.live_only();
                    }
                },
            )
            .on_mount_any(move |tx: &mut Tx| {
                if saved_x > ZERO {
                    tx.scroll_to_instant(row_id, saved_x, ZERO);
                }
            })
            .child(cover_scope(
                args.covers,
                args.revision,
                owner,
                args.ids,
                args.body,
            )),
    );

    col()
        .w_full()
        .gap(HEADING_GAP)
        .child(header)
        .child(viewport)
}

pub(super) fn render_home_tile(
    ctx: &RowContext<'_>,
    prefix: &str,
    position: usize,
    album: &Album,
    subtitle: Option<&str>,
    cover: Option<&Image>,
) -> El {
    let id = album.id.clone();
    let target = MenuTarget::Album(Box::new(album.clone()));
    let flight = CoverFlight::new(ctx.owner, prefix, position, album);
    let flight_key = flight.key.clone();
    let tile = Tile {
        flight: Some(&flight_key),
        ..Tile::album(album, AlbumSubtitle::Artist, cover)
    };
    let tile = match subtitle {
        Some(subtitle) => Tile {
            subtitle: Cow::Borrowed(subtitle),
            ..tile
        },
        None => tile,
    };
    tile.render(
        ctx.tile_width,
        &ctx.tiles(),
        move |shell: &mut Shell, _: &mut Tx| {
            shell.open_album_from_cover(id.clone(), flight.clone());
        },
    )
    .key(format!("{prefix}-{position}"))
    .on_secondary_press(move |shell: &mut Shell, point, tx| {
        shell.open_action_menu(target.clone(), (point.x, point.y), tx);
    })
}

pub(super) fn render_shelf(
    shelf: DiscoveryShelf,
    albums: &[Album],
    home: &Home,
    covers: &CoverCache<crate::shell::Shell>,
    ctx: &RowContext<'_>,
) -> El {
    let tiles: Vec<El> = albums
        .iter()
        .enumerate()
        .map(|(position, album)| {
            let cover = album.cover_art.as_ref().and_then(|art| covers.image(art));
            render_home_tile(ctx, shelf.tile_prefix(), position, album, None, cover)
        })
        .collect();
    let ids: HashSet<CoverArtId> = albums
        .iter()
        .filter_map(|album| album.cover_art.clone())
        .collect();
    render_row(
        RowArgs {
            row: HomeRow::Shelf(shelf),
            heading: shelf.heading(),
            see_all: shelf.see_all().map(|target| (shelf.see_all_id(), target)),
            covers: shelf.tile_prefix(),
            revision: home.cover_revision(shelf.tile_prefix()),
            ids,
            body: row().gap(COLUMN_GAP).children(tiles),
        },
        home.row_metrics[HomeRow::Shelf(shelf).index()],
        ctx,
    )
}

#[cfg(test)]
mod tests {
    use super::{DiscoveryShelf, HomeRow};

    #[test]
    fn row_indices_cover_every_row_once() {
        let indices: Vec<usize> = DiscoveryShelf::ALL
            .into_iter()
            .map(|shelf| HomeRow::Shelf(shelf).index())
            .collect();
        assert_eq!(HomeRow::MadeForYou.index(), 0);
        assert_eq!(HomeRow::OnThisDay.index(), 1);
        assert_eq!(indices, vec![2, 3, 4, 5]);
        assert_eq!(HomeRow::COUNT, 6);
    }
}
