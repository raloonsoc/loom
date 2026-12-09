use std::sync::Arc;

use gpui_kit::{AnyElement, AppContext, Context, Entity, ScrollHandle, SharedString, px};
use jiff::civil::Date;
use loom_domain::Album;
use loom_subsonic::{AlbumListType, MAX_PAGE_SIZE, Page, SubsonicError};

use super::HomePage;
use super::shelves::{HomeRow, TILE_WIDTH, render_row};
use crate::app_shell::action_menu::{ActionMenu, MenuTarget};
use crate::app_shell::album_grid::OpenAlbum;
use crate::app_shell::album_tile::{Tile, TileMenu, TileShape, render_tile};
use crate::app_shell::cover_cache::CoverCache;
use crate::assets::IconName;
use crate::music_library::MusicLibrary;

pub(super) const TILE_PREFIX: &str = "home-on-this-day";
const HEADING: &str = "On this day";
const MAX_CATALOG_PAGES: u32 = 200;

pub(super) struct Anniversary {
    pub(super) album: Album,
    pub(super) label: SharedString,
}

pub(super) fn fetch_catalog(library: &dyn MusicLibrary) -> Result<Vec<Album>, SubsonicError> {
    let mut catalog = Vec::new();
    for page in 0..MAX_CATALOG_PAGES {
        let offset = page * u32::from(MAX_PAGE_SIZE);
        let Ok(page) = Page::new(MAX_PAGE_SIZE, offset) else {
            break;
        };
        let albums = library.albums(&AlbumListType::AlphabeticalByName, page)?;
        let last_page = albums.len() < usize::from(MAX_PAGE_SIZE);
        catalog.extend(albums);
        if last_page {
            break;
        }
    }
    Ok(catalog)
}

fn years_ago_label(years: u16) -> String {
    match years {
        1 => "1 year ago today".to_owned(),
        years => format!("{years} years ago today"),
    }
}

pub(super) fn anniversaries(catalog: &[Album], today: Date) -> Vec<Anniversary> {
    let mut matches = catalog
        .iter()
        .filter_map(|album| {
            let years = album
                .metadata
                .original_release_date?
                .years_ago_today(today)?;
            Some((years, album))
        })
        .collect::<Vec<_>>();
    matches.sort_by_key(|(years, _)| *years);
    matches
        .into_iter()
        .map(|(years, album)| Anniversary {
            album: album.clone(),
            label: years_ago_label(years).into(),
        })
        .collect()
}

pub(super) fn render_on_this_day(
    anniversaries: &[Anniversary],
    covers: &Entity<CoverCache>,
    menu: &Entity<ActionMenu>,
    scroll: &ScrollHandle,
    cx: &mut Context<HomePage>,
) -> AnyElement {
    let tiles = anniversaries
        .iter()
        .enumerate()
        .map(|(position, Anniversary { album, label })| {
            let cover = album
                .cover_art
                .as_ref()
                .and_then(|id| covers.update(cx, |covers, cx| covers.cover(id, cx)));
            let id = album.id.clone();
            let view = cx.entity().downgrade();
            render_tile(
                Tile {
                    id: (TILE_PREFIX, position).into(),
                    name: album.name.clone().into(),
                    subtitle: label.clone(),
                    cover,
                    placeholder: IconName::Album,
                    shape: TileShape::Square,
                },
                px(TILE_WIDTH),
                move |_, _, cx| {
                    if let Some(view) = view.upgrade() {
                        view.update(cx, |_, cx| cx.emit(OpenAlbum(id.clone())));
                    }
                },
                Some(TileMenu {
                    menu: menu.clone(),
                    target: MenuTarget::Album(Box::new(album.clone())),
                }),
                cx,
            )
        })
        .collect();
    render_row(HEADING, None, HomeRow::OnThisDay, scroll, tiles, cx)
}

impl HomePage {
    pub(super) fn load_on_this_day(&mut self, cx: &mut Context<Self>) {
        if let Some(catalog) = &self.catalog {
            self.on_this_day = anniversaries(catalog, self.today.now.date());
            return;
        }
        if self.catalog_loading.is_some() {
            return;
        }
        let library = Arc::clone(&self.services.library);
        self.catalog_loading = Some(cx.spawn(async move |home, cx| {
            let result = cx
                .background_spawn(async move { fetch_catalog(library.as_ref()) })
                .await;
            if home
                .update(cx, |home, cx| home.finish_catalog(result, cx))
                .is_err()
            {
                tracing::debug!("the home page closed before the album catalog loaded");
            }
        }));
    }

    fn finish_catalog(
        &mut self,
        result: Result<Vec<Album>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        self.catalog_loading = None;
        match result {
            Ok(catalog) => {
                self.on_this_day = anniversaries(&catalog, self.today.now.date());
                self.catalog = Some(catalog);
                cx.notify();
            }
            Err(error) => tracing::warn!(%error, "could not load the album catalog"),
        }
    }

    #[cfg(test)]
    pub(super) fn on_this_day(&self) -> impl Iterator<Item = &Album> {
        self.on_this_day
            .iter()
            .map(|anniversary| &anniversary.album)
    }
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
