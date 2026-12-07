mod greeting;
mod recent;

use std::collections::HashMap;
use std::sync::Arc;

use gpui_kit::{
    AnyElement, AppContext, Context, Entity, EventEmitter, FontWeight, InteractiveElement,
    IntoElement, ParentElement, Pixels, Render, SharedString, StatefulInteractiveElement, Styled,
    Subscription, Task, Window, div, px,
};
use jiff::ZonedDateTime;
use loom_domain::{Album, HomeShelf};
use loom_subsonic::{Page as ListPage, SubsonicError};

use super::action_menu::ActionMenu;
use super::album_grid::OpenAlbum;
use super::album_tile::{AlbumSubtitle, OpenArtist, render_album_tiles, tile_width};
use super::cover_cache::CoverCache;
use super::library::LibraryContent;
use super::page_section::render_section;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::music_library::MusicLibrary;
use crate::theme::palette;
use greeting::{DayPart, date_caption};

const PAGE_ID: &str = "home-page";
const SHELF_SIZE: u16 = 12;

const PAGE_PADDING: f32 = 40.0;
const PAGE_BOTTOM_PADDING: f32 = 120.0;
const TITLE_SIZE: f32 = 32.0;
const SECTION_GAP: f32 = 32.0;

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

pub(super) struct HomePage {
    library: Arc<dyn MusicLibrary>,
    covers: Entity<CoverCache>,
    menu: Entity<ActionMenu>,
    shelves: HashMap<HomeShelf, Vec<Album>>,
    today: Today,
    played_labels: Vec<Option<SharedString>>,
    loading: Vec<Task<()>>,
    _covers_changed: Subscription,
}

impl EventEmitter<OpenAlbum> for HomePage {}

impl EventEmitter<OpenArtist> for HomePage {}

impl HomePage {
    pub(super) fn new(
        library: Arc<dyn MusicLibrary>,
        covers: Entity<CoverCache>,
        menu: Entity<ActionMenu>,
        cx: &mut Context<Self>,
    ) -> Self {
        let covers_changed = cx.observe(&covers, |_, _, cx| cx.notify());
        Self {
            library,
            covers,
            menu,
            shelves: HashMap::new(),
            today: Today::now(),
            played_labels: Vec::new(),
            loading: Vec::new(),
            _covers_changed: covers_changed,
        }
    }

    pub(super) fn reload(&mut self, cx: &mut Context<Self>) {
        let Ok(page) = ListPage::new(SHELF_SIZE, 0) else {
            return;
        };
        self.today = Today::now();
        self.loading = HomeShelf::ALL
            .into_iter()
            .map(|kind| self.load_shelf(kind, page, cx))
            .collect();
    }

    pub(super) fn date_caption(&self) -> SharedString {
        self.today.caption.clone()
    }

    fn load_shelf(&self, kind: HomeShelf, page: ListPage, cx: &mut Context<Self>) -> Task<()> {
        let library = Arc::clone(&self.library);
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
        cx.notify();
    }

    #[cfg(test)]
    pub(super) fn shelf(&self, kind: HomeShelf) -> Option<&[Album]> {
        self.shelves.get(&kind).map(Vec::as_slice)
    }

    fn render_shelves(&self, width: Pixels, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let recently_played = self.shelves.get(&HomeShelf::RecentlyPlayed).map(|albums| {
            render_section(
                recent::HEADING,
                recent::render_recently_played(albums, &self.played_labels, &self.covers, cx),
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
                    &self.covers,
                    Some(&self.menu),
                    width,
                    cx,
                );
                Some(render_section(heading(kind), tiles))
            })
            .collect::<Vec<_>>();
        recently_played.into_iter().chain(shelves).collect()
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
}
