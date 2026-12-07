mod featured;
mod greeting;
mod recent;

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use jiff::ZonedDateTime;
use loom_domain::{Album, HomeShelf, ServerId};
use loom_subsonic::{Page as ListPage, SubsonicError};

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::{AlbumSubtitle, OpenArtist, render_album_tiles, tile_width};
use super::cover_cache::CoverCache;
use super::library::LibraryContent;
use super::page_section::render_section;
use super::player_bar::PlayerBar;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::music_library::MusicLibrary;
use crate::theme::palette;
use featured::{FeaturedDay, featured_album, render_featured};
use greeting::{DayPart, date_caption};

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

const fn heading(shelf: HomeShelf) -> &'static str {
    match shelf {
        HomeShelf::RecentlyPlayed => "Recently played",
        HomeShelf::RecentlyAdded => "Recently added",
        HomeShelf::MostPlayed => "Most played",
        HomeShelf::HighestRated => "Highest rated",
        HomeShelf::Random => "Random picks",
        HomeShelf::Starred => "Starred",
    }
}

const fn tile_prefix(shelf: HomeShelf) -> &'static str {
    match shelf {
        HomeShelf::RecentlyPlayed => "home-recently-played",
        HomeShelf::RecentlyAdded => "home-recently-added",
        HomeShelf::MostPlayed => "home-most-played",
        HomeShelf::HighestRated => "home-highest-rated",
        HomeShelf::Random => "home-random",
        HomeShelf::Starred => "home-starred",
    }
}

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
    today: Today,
    played_labels: Vec<Option<SharedString>>,
    loading: Vec<Task<()>>,
    playing: Option<Task<()>>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenAlbum> for HomePage {}

impl EventEmitter<OpenArtist> for HomePage {}

impl HomePage {
    pub(super) fn new(services: HomeServices, cx: &mut Context<Self>) -> Self {
        let covers_changed = cx.observe(&services.covers, |_, _, cx| cx.notify());
        Self {
            services,
            shelves: HashMap::new(),
            settled: HashSet::new(),
            featured: None,
            today: Today::now(),
            played_labels: Vec::new(),
            loading: Vec::new(),
            playing: None,
            _covers_changed: covers_changed,
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Ok(page) = ListPage::new(SHELF_SIZE, 0) else {
            return;
        };
        self.today = Today::now();
        self.settled.clear();
        self.loading = HomeShelf::ALL
            .into_iter()
            .map(|kind| self.load_shelf(kind, page, cx))
            .collect();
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
        self.featured = featured_album(favorites, albums_of(HomeShelf::Random), &day).cloned();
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

    fn render_shelves(&self, width: Pixels, cx: &mut Context<Self>) -> Vec<AnyElement> {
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
        let shelves = HomeShelf::ALL
            .into_iter()
            .filter(|kind| *kind != HomeShelf::RecentlyPlayed)
            .filter_map(|kind| {
                let albums = self.shelves.get(&kind)?;
                let tiles = render_album_tiles(
                    tile_prefix(kind),
                    albums,
                    AlbumSubtitle::Artist,
                    &self.services.covers,
                    Some(&self.services.menu),
                    width,
                    cx,
                );
                Some(render_section(heading(kind), tiles))
            })
            .collect::<Vec<_>>();
        let featured = self
            .featured
            .as_ref()
            .map(|album| render_featured(album, &self.services.covers, cx));
        featured
            .into_iter()
            .chain(recently_played)
            .chain(shelves)
            .collect()
    }
}

impl Render for HomePage {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = tile_width(window);
        div()
            .id(PAGE_ID)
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
            .children(self.render_shelves(width, cx))
    }
}

impl AppShell {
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
mod tests {
    use std::sync::Arc;

    use gpui_kit as gpui;
    use gpui_kit::{Entity, TestAppContext};
    use loom_audio::Command;
    use loom_domain::HomeShelf;
    use loom_subsonic::AlbumListType;

    use super::HomePage;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::sidebar::LibraryView;
    use crate::app_shell::test_support::{
        FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary, MemorySettings, click, open_shell,
        open_shell_with, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};
    use crate::settings_store::SettingsStore;
    use loom_domain::Settings;

    fn home_page(cx: &TestAppContext, shell: &Entity<AppShell>) -> Option<Entity<HomePage>> {
        cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => Some(browser.home.clone()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        })
    }

    #[gpui::test]
    fn a_failing_shelf_does_not_hold_back_the_others(cx: &mut TestAppContext) {
        let library = FakeLibrary::failing_lists(vec![AlbumListType::Frequent]);
        let connector = Arc::new(FakeConnector::with_library(library));
        let opened = saved_server()
            .ok()
            .and_then(|server| open_shell(cx, connector, Some(server)).ok());
        assert!(opened.is_some(), "the library opens");
        let Some((window, shell)) = opened else {
            return;
        };
        cx.run_until_parked();
        assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

        let loaded = home_page(cx, &shell).map(|home| {
            cx.read(|cx| {
                let home = home.read(cx);
                HomeShelf::ALL.map(|shelf| home.shelf(shelf).map(<[_]>::len))
            })
        });

        assert_eq!(
            loaded,
            Some([Some(3), Some(3), None, Some(3), Some(3), Some(3)]),
            "every shelf but the failing most played one is delivered"
        );
    }

    #[gpui::test]
    fn starts_on_listen_now_with_its_shelves_and_the_date(cx: &mut TestAppContext) {
        let settings = Arc::new(MemorySettings::default());
        let opened = saved_server().ok().and_then(|server| {
            settings.save(&Settings::default()).ok()?;
            open_shell_with(cx, Arc::default(), &settings, Some(server)).ok()
        });
        assert!(opened.is_some(), "the library opens");
        let Some((_window, shell)) = opened else {
            return;
        };
        cx.run_until_parked();

        let recently_added = home_page(cx, &shell).and_then(|home| {
            cx.read(|cx| {
                home.read(cx)
                    .shelf(HomeShelf::RecentlyAdded)
                    .map(<[_]>::len)
            })
        });
        let breadcrumb = cx.update(|cx| shell.update(cx, |shell, cx| shell.breadcrumb(cx)));

        assert_eq!(recently_added, Some(3), "the start page loads its shelves");
        assert_eq!(breadcrumb.as_ref().map(|crumb| crumb.root), Some("Home"));
        assert!(
            breadcrumb.and_then(|crumb| crumb.caption).is_some(),
            "the header shows today's date"
        );
    }

    #[gpui::test]
    fn clicking_a_recently_played_album_opens_it(cx: &mut TestAppContext) {
        let opened = saved_server()
            .ok()
            .and_then(|server| open_shell(cx, Arc::default(), Some(server)).ok());
        assert!(opened.is_some(), "the library opens");
        let Some((window, shell)) = opened else {
            return;
        };
        cx.run_until_parked();
        assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

        assert!(click(cx, window, (super::recent::ROW_PREFIX, 0_usize)).is_some());

        let album = cx.read(|cx| match &shell.read(cx).screen {
            Screen::Library {
                content: LibraryContent::Ready(browser),
                ..
            } => browser
                .album
                .as_ref()
                .and_then(|(page, _)| page.read(cx).title()),
            Screen::Library { .. } | Screen::Connect(_) => None,
        });
        assert_eq!(album, Some(FIRST_ALBUM_TITLE.into()));
    }

    #[gpui::test]
    fn features_a_favorite_and_plays_it_from_the_hero(cx: &mut TestAppContext) {
        let connector = Arc::new(FakeConnector::default());
        let opened = saved_server()
            .ok()
            .and_then(|server| open_shell(cx, Arc::clone(&connector), Some(server)).ok());
        assert!(opened.is_some(), "the library opens");
        let Some((window, shell)) = opened else {
            return;
        };
        cx.run_until_parked();
        assert!(click(cx, window, LibraryView::Home.entry_id()).is_some());

        let featured = home_page(cx, &shell)
            .and_then(|home| cx.read(|cx| home.read(cx).featured().map(|album| album.id.clone())));
        assert!(featured.is_some(), "an album is featured");
        assert!(click(cx, window, super::featured::FEATURED_PLAY_ID).is_some());

        let played =
            connector
                .player
                .commands()
                .into_iter()
                .rev()
                .find_map(|command| match command {
                    Command::Play(queue) => {
                        queue.current().and_then(|track| track.album_id.clone())
                    }
                    _ => None,
                });
        assert_eq!(played, featured, "Play starts the featured album");
    }
}
