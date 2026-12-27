use std::collections::HashSet;

use jiff::civil::Date;
use loom_domain::{Album, CoverArtId};
use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE, Page as ListPage, SubsonicError};
use rune::{El, row};

use super::Home;
use super::shelves::{HomeRow, RowArgs, RowContext, render_home_tile, render_row};
use crate::shell::album_tile::{COLUMN_GAP, TileStyle};
use crate::{CoverCache, MusicLibrary};

pub(super) const TILE_PREFIX: &str = "home-on-this-day";
pub(super) const HEADING: &str = "On this day";
const MAX_CATALOG_PAGES: u32 = 200;
const FIRST_PAGE: u32 = 0;

pub(super) struct Anniversary {
    pub(super) album: Album,
    pub(super) label: String,
}

pub(super) fn fetch_catalog(library: &dyn MusicLibrary) -> Result<Vec<Album>, SubsonicError> {
    let mut catalog = Vec::new();
    for page in FIRST_PAGE..MAX_CATALOG_PAGES {
        let Ok(list_page) = ListPage::new(MAX_PAGE_SIZE, page * u32::from(MAX_PAGE_SIZE)) else {
            break;
        };
        let albums = library.albums(&AlbumListType::AlphabeticalByName, list_page)?;
        let complete = albums.len() < usize::from(MAX_PAGE_SIZE);
        catalog.extend(albums);
        if complete {
            break;
        }
    }
    Ok(catalog)
}

pub(super) fn anniversaries(catalog: &[Album], today: Date) -> Vec<Anniversary> {
    let mut found: Vec<(u16, &Album)> = catalog
        .iter()
        .filter_map(|album| {
            let years = album
                .metadata
                .original_release_date?
                .years_ago_today(today)?;
            Some((years, album))
        })
        .collect();
    found.sort_by_key(|(years, _)| *years);
    found
        .into_iter()
        .map(|(years, album)| Anniversary {
            album: album.clone(),
            label: years_ago_label(years),
        })
        .collect()
}

fn years_ago_label(years: u16) -> String {
    match years {
        1 => "1 year ago today".to_owned(),
        _ => format!("{years} years ago today"),
    }
}

pub(super) fn render_on_this_day(
    home: &Home,
    covers: &CoverCache<crate::shell::Shell>,
    ctx: &RowContext<'_>,
) -> Option<El> {
    if home.on_this_day.is_empty() {
        return None;
    }
    let style = TileStyle {
        palette: ctx.theme.palette,
        scale: ctx.scale,
        reduced_motion: ctx.cx.is_reduced_motion(),
    };
    let tiles: Vec<El> = home
        .on_this_day
        .iter()
        .enumerate()
        .map(|(position, item)| {
            let cover = item
                .album
                .cover_art
                .as_ref()
                .and_then(|art| covers.image(art));
            render_home_tile(
                ctx.owner,
                TILE_PREFIX,
                position,
                &item.album,
                Some(item.label.as_str()),
                cover,
                &style,
            )
        })
        .collect();
    let ids: HashSet<CoverArtId> = home
        .on_this_day
        .iter()
        .filter_map(|item| item.album.cover_art.clone())
        .collect();
    Some(render_row(
        RowArgs {
            row: HomeRow::OnThisDay,
            heading: HEADING,
            see_all: None,
            covers: TILE_PREFIX,
            revision: home.cover_revision(TILE_PREFIX),
            ids,
            body: row().gap(COLUMN_GAP).children(tiles),
        },
        home.row_metrics[HomeRow::OnThisDay.index()],
        ctx,
    ))
}

#[cfg(test)]
mod tests {
    use super::years_ago_label;

    #[test]
    fn says_how_many_years_ago_the_album_came_out() {
        assert_eq!(years_ago_label(1), "1 year ago today");
        assert_eq!(years_ago_label(5), "5 years ago today");
    }
}
