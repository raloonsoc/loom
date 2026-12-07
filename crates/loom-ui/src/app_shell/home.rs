mod featured;
mod greeting;
mod on_this_day;
mod recent;
mod shelves;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, TestSupportExt, Window, div, px,
};
use jiff::ZonedDateTime;
use loom_domain::{Album, HomeShelf, Rating, ServerId};
use loom_subsonic::{Page as ListPage, SubsonicError};

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::library::LibraryContent;
use super::page_section::render_section;
use super::player_bar::PlayerBar;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::music_library::MusicLibrary;
use crate::theme::palette;
use featured::{FeaturedDay, featured_album, forgotten_favorites, render_featured};
use greeting::{DayPart, date_caption};
use on_this_day::{Anniversary, anniversaries, fetch_catalog, render_on_this_day};
pub(super) use shelves::SeeAll;
use shelves::{DiscoveryShelf, render_shelf};

const PAGE_ID: &str = "home-page";
const SHELF_SIZE: u16 = 12;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const TITLE_SIZE: f32 = 32.0;
const SECTION_GAP: f32 = 32.0;
const FEATURED_SOURCES: [HomeShelf; 3] = [
    HomeShelf::Starred,
    HomeShelf::HighestRated,
    HomeShelf::Random,
];

struct Today {
    now: ZonedDateTime,
    part: DayPart,
    caption: SharedString,
}

impl Today {
    fn now() -> Self {
        let now = ZonedDateTime::now();
        Self {
            part: DayPart::from(now.time()),
            caption: date_caption(now.date()).into(),
            now,
        }
    }
}

pub(super) struct HomeServices {
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) covers: Entity<CoverCache>,
    pub(super) menu: Entity<ActionMenu>,
    pub(super) player: Option<Entity<PlayerBar>>,
    pub(super) server: ServerId,
}

pub(super) struct HomePage {
    services: HomeServices,
    shelves: HashMap<HomeShelf, Vec<Album>>,
    settled: HashSet<HomeShelf>,
    featured: Option<Album>,
    rediscover: Vec<Album>,
    catalog: Option<Vec<Album>>,
    on_this_day: Vec<Anniversary>,
    today: Today,
    played_labels: Vec<Option<SharedString>>,
    loading: Vec<Task<()>>,
    playing: Option<Task<()>>,
    catalog_loading: Option<Task<()>>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenAlbum> for HomePage {}

impl EventEmitter<OpenArtist> for HomePage {}

impl EventEmitter<SeeAll> for HomePage {}

impl HomePage {
    pub(super) fn new(services: HomeServices, cx: &mut Context<Self>) -> Self {
        let covers_changed = cx.observe(&services.covers, |_, _, cx| cx.notify());
        Self {
            services,
            shelves: HashMap::new(),
            settled: HashSet::new(),
            featured: None,
            rediscover: Vec::new(),
            catalog: None,
            on_this_day: Vec::new(),
            today: Today::now(),
            played_labels: Vec::new(),
            loading: Vec::new(),
            playing: None,
            catalog_loading: None,
            _covers_changed: covers_changed,
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Ok(page) = ListPage::new(SHELF_SIZE, 0) else {
            return;
        };
        self.today = Today::now();
        self.settled.clear();
        self.load_on_this_day(cx);
        self.loading = HomeShelf::ALL
            .into_iter()
            .map(|kind| self.load_shelf(kind, page, cx))
            .collect();
    }

    fn load_on_this_day(&mut self, cx: &mut Context<Self>) {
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

    pub(super) fn date_caption(&self) -> SharedString {
        self.today.caption.clone()
    }

    fn load_shelf(&self, kind: HomeShelf, page: ListPage, cx: &mut Context<Self>) -> Task<()> {
        let library = Arc::clone(&self.services.library);
        cx.spawn(async move |home, cx| {
            let result = cx
                .background_spawn(async move { library.albums(&kind.into(), page) })
                .await;
            if home
                .update(cx, |home, cx| home.finish_shelf(kind, result, cx))
                .is_err()
            {
                tracing::debug!("the home page closed before a shelf loaded");
            }
        })
    }

    fn finish_shelf(
        &mut self,
        kind: HomeShelf,
        result: Result<Vec<Album>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let result = result.map(|mut albums| {
            if kind == HomeShelf::HighestRated {
                albums.retain(|album| album.rating != Rating::Unrated);
            }
            albums
        });
        match result {
            Ok(albums) if albums.is_empty() => {
                self.shelves.remove(&kind);
            }
            Ok(mut albums) => {
                if kind == HomeShelf::RecentlyPlayed {
                    recent::most_recent_first(&mut albums);
                    self.played_labels = recent::played_labels(&self.today.now, &albums);
                }
                self.shelves.insert(kind, albums);
            }
            Err(error) => {
                tracing::warn!(%error, ?kind, "could not load a home shelf");
            }
        }
        self.settled.insert(kind);
        if FEATURED_SOURCES
            .iter()
            .all(|source| self.settled.contains(source))
        {
            self.choose_featured();
        }
        cx.notify();
    }

    fn choose_featured(&mut self) {
        let albums_of = |kind| self.shelves.get(&kind).map_or(&[][..], Vec::as_slice);
        let day = FeaturedDay {
            today: self.today.now.date(),
            now: self.today.now.timestamp(),
            server: &self.services.server,
        };
        let favorites = albums_of(HomeShelf::Starred)
            .iter()
            .chain(albums_of(HomeShelf::HighestRated));
        let forgotten = forgotten_favorites(favorites, &day);
        let featured = featured_album(&forgotten, albums_of(HomeShelf::Random), &day).cloned();
        self.rediscover = forgotten
            .into_iter()
            .filter(|album| {
                featured
                    .as_ref()
                    .is_none_or(|featured| featured.id != album.id)
            })
            .cloned()
            .collect();
        self.featured = featured;
    }

    fn play_featured(&mut self, shuffled: bool, cx: &mut Context<Self>) {
        let (Some(album), Some(player)) = (&self.featured, &self.services.player) else {
            return;
        };
        let (library, id) = (Arc::clone(&self.services.library), album.id.clone());
        let player = player.downgrade();
        self.playing = Some(cx.spawn(async move |_, cx| {
            let tracks = match cx.background_spawn(async move { library.album(&id) }).await {
                Ok(detail) => detail.tracks,
                Err(error) => {
                    tracing::warn!(%error, "could not load the featured album's tracks");
                    return;
                }
            };
            let outcome = player.update(cx, |player, cx| {
                if shuffled {
                    player.play_shuffled(tracks, cx);
                } else {
                    player.play(tracks, 0);
                }
            });
            if outcome.is_err() {
                tracing::debug!("the player closed before the featured album loaded");
            }
        }));
    }

    #[cfg(test)]
    pub(super) fn featured(&self) -> Option<&Album> {
        self.featured.as_ref()
    }

    #[cfg(test)]
    pub(super) fn shelf(&self, kind: HomeShelf) -> Option<&[Album]> {
        self.shelves.get(&kind).map(Vec::as_slice)
    }

    fn render_shelves(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let recently_played = self.shelves.get(&HomeShelf::RecentlyPlayed).map(|albums| {
            render_section(
                recent::HEADING,
                recent::render_recently_played(
                    albums,
                    &self.played_labels,
                    &self.services.covers,
                    cx,
                ),
            )
        });
        let shelves = DiscoveryShelf::ALL
            .into_iter()
            .filter_map(|shelf| {
                let albums = match shelf.source() {
                    Some(kind) => self.shelves.get(&kind)?,
                    None if self.rediscover.is_empty() => return None,
                    None => &self.rediscover,
                };
                Some(render_shelf(
                    shelf,
                    albums,
                    &self.services.covers,
                    &self.services.menu,
                    cx,
                ))
            })
            .collect::<Vec<_>>();
        let featured = self
            .featured
            .as_ref()
            .map(|album| render_featured(album, &self.services.covers, cx));
        let on_this_day = (!self.on_this_day.is_empty()).then(|| {
            render_on_this_day(
                &self.on_this_day,
                &self.services.covers,
                &self.services.menu,
                cx,
            )
        });
        featured
            .into_iter()
            .chain(recently_played)
            .chain(on_this_day)
            .chain(shelves)
            .collect()
    }
}

impl Render for HomePage {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id(PAGE_ID)
            .test_support()
            .size_full()
            .overflow_y_scroll()
            .p(px(PAGE_PADDING))
            .pb(px(PAGE_BOTTOM_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(self.today.part.greeting()),
            )
            .children(self.render_shelves(cx))
    }
}

impl AppShell {
    pub(super) fn see_all(&mut self, target: SeeAll, cx: &mut Context<Self>) {
        match target {
            SeeAll::Favorites => self.show_view(LibraryView::Favorites, cx),
            SeeAll::Albums(sort) => {
                self.show_view(LibraryView::Albums, cx);
                if let Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } = &self.screen
                {
                    browser.grid.update(cx, |grid, cx| grid.set_sort(sort, cx));
                }
            }
        }
    }

    pub(super) fn load_home_if_shown(&self, cx: &mut Context<Self>) {
        if let Screen::Library {
            page: Page::Library(LibraryView::Home),
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
        {
            browser.home.update(cx, HomePage::reload);
        }
    }
}

#[cfg(test)]
mod tests;
