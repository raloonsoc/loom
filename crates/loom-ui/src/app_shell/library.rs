use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, AnyView, App, AppContext, Context, Div, ElementId, Entity, FontWeight,
    InteractiveElement, IntoElement, ParentElement, SharedString, Styled, Subscription, Task,
    TestSupportExt, Window, div, px,
};
use loom_domain::{MediaControlRequest, Server, Settings};

use super::action_menu::{ActionMenu, MenuRequest, MenuServices};
use super::album_detail::AlbumPage;
use super::album_filter::OpenAlbumFilter;
use super::album_grid::{AlbumGrid, AlbumSortChanged, OpenAlbum};
use super::album_tile::OpenArtist;
use super::annotation_sync::AnnotationSync;
use super::artist_grid::ArtistGrid;
use super::artist_page::ArtistPage;
use super::browse_list::BrowseList;
use super::command_palette::{CommandPalette, PaletteServices};
use super::cover_cache::CoverCache;
use super::custom_covers::{CoverRejected, CustomCovers};
use super::favorites::FavoritesView;
use super::home::{HomePage, HomeServices, SeeAll};
use super::immersive::Immersion;
use super::instant_mix::{InstantMix, MixUnavailable};
use super::library_extras::LibraryExtras;
use super::media_bridge::MediaBridge;
use super::player_bar::{
    MediaChanged, ModesChanged, OutputChosen, PlayerBar, PlayerPreferences, PlayerServices, Sheet,
    SheetChanged, VolumeChanged,
};
use super::playlist_page::PlaylistPage;
use super::playlist_shelf::{OpenPlaylist, PlaylistShelf};
use super::playlists::{PlaylistEvent, Playlists};
use super::scrobble_sync::ScrobbleSync;
use super::sidebar::LibraryView;
use super::{AppShell, Page, Screen};
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playback::Playback;
use crate::playlist_covers::PlaylistCovers;
use crate::scrobble_backlog::ScrobbleBacklog;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::settings_store::SettingsStore;
use crate::theme::palette;

type Wired<T, const N: usize> = (Entity<T>, [Subscription; N]);

const CONNECTING_LABEL: &str = "Connecting to";
const EMPTY_PAGE: &str = "page-empty";
const CONNECTING_PAGE: &str = "page-connecting";
const FAILED_PAGE: &str = "page-failed";
pub(super) const PAGE_LAYER_ID: &str = "page-layer";

const PAGE_PADDING: f32 = 40.0;
const SECTION_GAP: f32 = 8.0;
const TITLE_SIZE: f32 = 32.0;
const BODY_SIZE: f32 = 14.0;
const PLAYER_BAR_INSET: f32 = 16.0;

pub(super) struct Browser {
    pub(super) library: Arc<dyn MusicLibrary>,
    pub(super) covers: Entity<CoverCache>,
    pub(super) player_bar: Option<Entity<PlayerBar>>,
    pub(super) home: Entity<HomePage>,
    pub(super) grid: Entity<AlbumGrid>,
    pub(super) album: Option<(Entity<AlbumPage>, [Subscription; 2])>,
    pub(super) artist: Option<(Entity<ArtistPage>, [Subscription; 3])>,
    pub(super) filtered: Option<(Entity<AlbumGrid>, [Subscription; 3])>,
    pub(super) artists: Entity<ArtistGrid>,
    pub(super) genres: Entity<BrowseList>,
    pub(super) decades: Entity<BrowseList>,
    pub(super) palette: Entity<CommandPalette>,
    pub(super) favorites: Entity<FavoritesView>,
    pub(super) shelf: Entity<PlaylistShelf>,
    pub(super) playlists: Entity<Playlists>,
    pub(super) playlist: Option<(Entity<PlaylistPage>, [Subscription; 2])>,
    pub(super) custom_covers: Entity<CustomCovers>,
    pub(super) annotations: Entity<AnnotationSync>,
    pub(super) action_menu: Entity<ActionMenu>,
    pub(super) mix: Entity<InstantMix>,
    pub(super) extras: LibraryExtras,
    _menu_requests: Subscription,
    _mix_unavailable: Subscription,
    _cover_rejected: Subscription,
    _home_events: [Subscription; 3],
    _album_events: [Subscription; 3],
    _browse_events: [Subscription; 2],
    _artist_events: Subscription,
    _palette_events: [Subscription; 2],
    _favorites_events: [Subscription; 2],
    _playlist_events: [Subscription; 2],
    _player_events: [Option<Subscription>; 7],
    _backdrop_colors: Subscription,
    _auto_refresh: Task<()>,
}

impl Browser {
    fn shown_view(&self, view: LibraryView) -> Option<AnyView> {
        if let Some((page, _)) = &self.album {
            return Some(page.clone().into());
        }
        if let Some((page, _)) = &self.artist {
            return Some(page.clone().into());
        }
        if let Some((grid, _)) = &self.filtered {
            return Some(grid.clone().into());
        }
        Some(match view {
            LibraryView::Home => self.home.clone().into(),
            LibraryView::Albums => self.grid.clone().into(),
            LibraryView::Artists => self.artists.clone().into(),
            LibraryView::Genres => self.genres.clone().into(),
            LibraryView::Years => self.decades.clone().into(),
            LibraryView::Favorites => self.favorites.clone().into(),
            LibraryView::Folders => self.extras.folder_view.clone().into(),
            LibraryView::Radio => self.extras.radio.clone().into(),
            LibraryView::Podcasts => self.extras.podcasts.clone().into(),
            LibraryView::Playlists => self.playlist.as_ref()?.0.clone().into(),
        })
    }

    pub(super) fn sheet(&self, cx: &App) -> Sheet {
        self.player_bar
            .as_ref()
            .map_or(Sheet::Closed, |bar| bar.read(cx).sheet)
    }
}

pub(super) enum LibraryContent {
    Connecting,
    Ready(Box<Browser>),
    Failed(ConnectError),
}

impl LibraryContent {
    fn player(
        library: &Arc<dyn MusicLibrary>,
        (playback, backlog, lyrics): (
            Option<Playback>,
            Arc<dyn ScrobbleBacklog>,
            Arc<dyn LyricsIndex>,
        ),
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<CoverCache>, Option<Entity<PlayerBar>>) {
        let covers = cx.new(|_| CoverCache::new(Arc::clone(library)));
        let services = PlayerServices {
            covers: covers.clone(),
            library: Arc::clone(library),
            lyrics,
            scrobbles: cx.new(|cx| ScrobbleSync::new(Arc::clone(library), backlog, cx)),
        };
        let preferences = PlayerPreferences::from(settings);
        let player_bar = playback.map(|playback| {
            cx.new(|cx| PlayerBar::new(playback, services, preferences, window, cx))
        });
        (covers, player_bar)
    }

    pub(super) fn ready(
        session: Session,
        (settings, store): (Settings, Arc<dyn SettingsStore>),
        media: &Entity<MediaBridge>,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let Session {
            server,
            library,
            playback,
            backlog,
            lyrics,
            playlist_covers,
        } = session;
        media.update(cx, |bridge, _| {
            bridge.connect(server.id.clone(), Arc::clone(&library));
        });
        let (covers, player_bar) = Self::player(
            &library,
            (playback, backlog, Arc::clone(&lyrics)),
            settings,
            window,
            cx,
        );
        let player_events = Self::player_events(player_bar.as_ref(), media, window, cx);
        let (custom_covers, cover_rejected) = Self::custom_covers(playlist_covers, cx);
        let (playlists, shelf, playlist_events) =
            Self::playlists(&library, (&covers, &custom_covers), window, cx);
        let annotations = cx.new(|_| AnnotationSync::new(Arc::clone(&library)));
        let (mix, mix_unavailable) = Self::instant_mix(&library, player_bar.as_ref(), cx);
        let (action_menu, menu_requests) = Self::action_menu(
            MenuServices {
                library: Arc::clone(&library),
                playlists: playlists.clone(),
                favorites: annotations.clone(),
                player: player_bar.clone(),
                covers: covers.clone(),
                mix: mix.clone(),
            },
            window,
            cx,
        );
        let (grid, album_events) = Self::album_grid(
            (&library, &covers, player_bar.as_ref()),
            (&action_menu, &mix),
            settings,
            window,
            cx,
        );
        let (genres, decades, browse_events) = Self::browse_lists(&library, &grid, window, cx);
        let (artists, artist_events) = Self::artist_grid(&library, &covers, window, cx);
        let (favorites, favorites_events) = Self::favorites(
            (&library, &covers, &annotations),
            (player_bar.as_ref(), &action_menu),
            window,
            cx,
        );
        let ((home, home_events), (palette, palette_events)) = Self::finders(
            (&library, &covers, lyrics),
            (&action_menu, &mix),
            (player_bar.as_ref(), &server),
            window,
            cx,
        );
        let extras = LibraryExtras::new(
            (&library, store, &server),
            (&covers, player_bar.as_ref(), &action_menu),
            window,
            cx,
        );

        Self::Ready(Box::new(Browser {
            _backdrop_colors: AppShell::observe_backdrop_colors(&covers, cx),
            library,
            covers,
            player_bar,
            home,
            grid,
            album: None,
            artist: None,
            filtered: None,
            artists,
            genres,
            decades,
            palette,
            favorites,
            shelf,
            playlists,
            playlist: None,
            custom_covers,
            annotations,
            action_menu,
            mix,
            extras,
            _menu_requests: menu_requests,
            _mix_unavailable: mix_unavailable,
            _cover_rejected: cover_rejected,
            _home_events: home_events,
            _album_events: album_events,
            _browse_events: browse_events,
            _artist_events: artist_events,
            _palette_events: palette_events,
            _favorites_events: favorites_events,
            _playlist_events: playlist_events,
            _player_events: player_events,
            _auto_refresh: AppShell::schedule_library_refresh(cx),
        }))
    }

    fn album_grid(
        (library, covers, player_bar): (
            &Arc<dyn MusicLibrary>,
            &Entity<CoverCache>,
            Option<&Entity<PlayerBar>>,
        ),
        (menu, mix): (&Entity<ActionMenu>, &Entity<InstantMix>),
        settings: Settings,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<AlbumGrid>, [Subscription; 3]) {
        let grid = cx.new(|cx| {
            AlbumGrid::new(
                Arc::clone(library),
                covers.clone(),
                player_bar.cloned(),
                menu.clone(),
                settings,
                cx,
            )
            .with_mix(mix.clone())
        });
        let events = [
            cx.subscribe_in(&grid, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&grid, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
            cx.subscribe(&grid, |shell, _, AlbumSortChanged(sort), cx| {
                let sort = *sort;
                shell.change_settings(|settings| settings.album_sort = sort, cx);
            }),
        ];
        (grid, events)
    }

    fn custom_covers(
        playlist_covers: Arc<dyn PlaylistCovers>,
        cx: &mut Context<AppShell>,
    ) -> (Entity<CustomCovers>, Subscription) {
        let custom_covers = cx.new(|_| CustomCovers::new(playlist_covers));
        let rejected = cx.subscribe(&custom_covers, |shell, _, CoverRejected(message), cx| {
            shell.show_notice(*message, cx);
        });
        (custom_covers, rejected)
    }

    fn instant_mix(
        library: &Arc<dyn MusicLibrary>,
        player_bar: Option<&Entity<PlayerBar>>,
        cx: &mut Context<AppShell>,
    ) -> (Entity<InstantMix>, Subscription) {
        let mix = cx.new(|_| InstantMix::new(Arc::clone(library), player_bar.cloned()));
        let unavailable = cx.subscribe(&mix, |shell, _, MixUnavailable(message), cx| {
            shell.show_notice(*message, cx);
        });
        (mix, unavailable)
    }

    fn artist_grid(
        library: &Arc<dyn MusicLibrary>,
        covers: &Entity<CoverCache>,
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<ArtistGrid>, Subscription) {
        let artists = cx.new(|cx| ArtistGrid::new(Arc::clone(library), covers.clone(), cx));
        let events = cx.subscribe_in(&artists, window, |shell, _, OpenArtist(id), window, cx| {
            shell.open_artist(id.clone(), window, cx);
        });
        (artists, events)
    }

    fn player_events(
        player_bar: Option<&Entity<PlayerBar>>,
        media: &Entity<MediaBridge>,
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> [Option<Subscription>; 7] {
        let modes_changed = player_bar.map(|bar| {
            cx.subscribe(bar, |shell, _, modes: &ModesChanged, cx| {
                shell.remember_modes(*modes, cx);
            })
        });
        let sheet_changed =
            player_bar.map(|bar| cx.subscribe(bar, |_, _, _: &SheetChanged, cx| cx.notify()));
        let media_requests = player_bar.cloned().map(|bar| {
            cx.subscribe_in(
                media,
                window,
                move |_, _, request: &MediaControlRequest, window, cx| {
                    bar.update(cx, |bar, cx| bar.handle_media_request(*request, window, cx));
                },
            )
        });
        let media_changed = player_bar.map(|bar| {
            let media = media.clone();
            cx.subscribe(bar, move |_, _, MediaChanged(update): &MediaChanged, cx| {
                media.update(cx, |bridge, cx| bridge.show(update.clone(), cx));
            })
        });
        let open_artist = player_bar.map(|bar| {
            cx.subscribe_in(bar, window, |shell, _, OpenArtist(id), window, cx| {
                shell.collapse_now_playing(cx);
                shell.open_artist(id.clone(), window, cx);
            })
        });
        let output_chosen = player_bar.map(|bar| {
            cx.subscribe(bar, |shell, _, OutputChosen(device): &OutputChosen, cx| {
                shell.remember_output_device(device.clone(), cx);
            })
        });
        let volume_changed = player_bar.map(|bar| {
            cx.subscribe_in(
                bar,
                window,
                |shell, _, VolumeChanged(volume): &VolumeChanged, window, cx| {
                    shell.remember_volume(*volume, window, cx);
                },
            )
        });
        [
            modes_changed,
            sheet_changed,
            media_requests,
            media_changed,
            open_artist,
            output_chosen,
            volume_changed,
        ]
    }

    fn browse_lists(
        library: &Arc<dyn MusicLibrary>,
        grid: &Entity<AlbumGrid>,
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<BrowseList>, Entity<BrowseList>, [Subscription; 2]) {
        let genres = cx.new(|cx| BrowseList::genres(Arc::clone(library), cx));
        let decades = cx.new(|cx| BrowseList::decades(grid.clone(), cx));
        let events = [&genres, &decades].map(|list| {
            cx.subscribe_in(
                list,
                window,
                |shell, _, OpenAlbumFilter(filter), window, cx| {
                    shell.open_album_filter(filter.clone(), window, cx);
                },
            )
        });
        (genres, decades, events)
    }

    fn action_menu(
        services: MenuServices,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<ActionMenu>, Subscription) {
        let menu = cx.new(|cx| ActionMenu::new(services, cx));
        let requests = cx.subscribe_in(
            &menu,
            window,
            |shell, _, request: &MenuRequest, window, cx| {
                shell.handle_menu_request(request, window, cx);
            },
        );
        (menu, requests)
    }

    fn playlists(
        library: &Arc<dyn MusicLibrary>,
        (covers, custom_covers): (&Entity<CoverCache>, &Entity<CustomCovers>),
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<Playlists>, Entity<PlaylistShelf>, [Subscription; 2]) {
        let playlists = cx.new(|cx| Playlists::new(Arc::clone(library), cx));
        let shelf = cx.new(|cx| {
            PlaylistShelf::new(playlists.clone(), covers.clone(), window, cx)
                .with_custom_covers(custom_covers.clone(), cx)
        });
        let events = [
            cx.subscribe_in(&shelf, window, |shell, _, OpenPlaylist(id), window, cx| {
                shell.open_playlist(id.clone(), window, cx);
            }),
            cx.subscribe_in(
                &playlists,
                window,
                |shell, _, event: &PlaylistEvent, window, cx| {
                    shell.handle_playlist_event(event, window, cx);
                },
            ),
        ];
        (playlists, shelf, events)
    }

    fn favorites(
        (library, covers, annotations): (
            &Arc<dyn MusicLibrary>,
            &Entity<CoverCache>,
            &Entity<AnnotationSync>,
        ),
        (player_bar, menu): (Option<&Entity<PlayerBar>>, &Entity<ActionMenu>),
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<FavoritesView>, [Subscription; 2]) {
        let favorites = cx.new(|cx| {
            FavoritesView::new(
                Arc::clone(library),
                covers.clone(),
                annotations,
                player_bar.cloned(),
                menu,
                cx,
            )
        });
        let events = [
            cx.subscribe_in(&favorites, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(
                &favorites,
                window,
                |shell, _, OpenArtist(id), window, cx| {
                    shell.open_artist(id.clone(), window, cx);
                },
            ),
        ];
        (favorites, events)
    }

    fn home(
        (library, covers, menu): (
            &Arc<dyn MusicLibrary>,
            &Entity<CoverCache>,
            &Entity<ActionMenu>,
        ),
        player: Option<&Entity<PlayerBar>>,
        server: &Server,
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<HomePage>, [Subscription; 3]) {
        let services = HomeServices {
            library: Arc::clone(library),
            covers: covers.clone(),
            menu: menu.clone(),
            player: player.cloned(),
            server: server.id.clone(),
        };
        let home = cx.new(|cx| HomePage::new(services, cx));
        let events = [
            cx.subscribe_in(&home, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&home, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
            cx.subscribe(&home, |shell, _, target: &SeeAll, cx| {
                shell.see_all(*target, cx);
            }),
        ];
        (home, events)
    }

    fn finders(
        (library, covers, lyrics): (
            &Arc<dyn MusicLibrary>,
            &Entity<CoverCache>,
            Arc<dyn LyricsIndex>,
        ),
        (menu, mix): (&Entity<ActionMenu>, &Entity<InstantMix>),
        (player, server): (Option<&Entity<PlayerBar>>, &Server),
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Wired<HomePage, 3>, Wired<CommandPalette, 2>) {
        let home = Self::home((library, covers, menu), player, server, window, cx);
        let palette = Self::palette((library, covers, lyrics), (menu, mix), player, window, cx);
        (home, palette)
    }

    fn palette(
        (library, covers, lyrics): (
            &Arc<dyn MusicLibrary>,
            &Entity<CoverCache>,
            Arc<dyn LyricsIndex>,
        ),
        (menu, mix): (&Entity<ActionMenu>, &Entity<InstantMix>),
        player: Option<&Entity<PlayerBar>>,
        window: &mut Window,
        cx: &mut Context<AppShell>,
    ) -> (Entity<CommandPalette>, [Subscription; 2]) {
        let services = PaletteServices {
            library: Arc::clone(library),
            covers: covers.clone(),
            player: player.cloned(),
            menu: menu.clone(),
            mix: mix.clone(),
            lyrics,
        };
        let palette = cx.new(|cx| CommandPalette::new(services, window, cx));
        let events = [
            cx.subscribe_in(&palette, window, |shell, _, OpenAlbum(id), window, cx| {
                shell.open_album(id.clone(), window, cx);
            }),
            cx.subscribe_in(&palette, window, |shell, _, OpenArtist(id), window, cx| {
                shell.open_artist(id.clone(), window, cx);
            }),
        ];
        (palette, events)
    }
}

impl AppShell {
    pub(super) fn resume(
        connector: Arc<dyn ServerConnector>,
        server: Server,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        cx.spawn_in(window, async move |shell, cx| {
            let result = cx
                .background_spawn(async move { connector.resume(server) })
                .await;
            if shell
                .update_in(cx, |shell, window, cx| {
                    shell.finish_resume(result, window, cx);
                })
                .is_err()
            {
                tracing::debug!("the app shell closed before the server reconnected");
            }
        })
        .detach();
    }

    fn finish_resume(
        &mut self,
        result: Result<Session, ConnectError>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let content = match result {
            Ok(session) => LibraryContent::ready(
                session,
                (self.settings, Arc::clone(&self.settings_store)),
                &self.media.clone(),
                window,
                cx,
            ),
            Err(error) => LibraryContent::Failed(error),
        };
        if let Screen::Library {
            content: current, ..
        } = &mut self.screen
        {
            *current = content;
        }
        self.load_home_if_shown(cx);
        self.restore_output_device(cx);
        cx.notify();
    }

    pub(super) fn render_library(
        &self,
        server: &Server,
        page: Page,
        content: &LibraryContent,
        immersion: Immersion,
        cx: &Context<Self>,
    ) -> impl IntoElement {
        let shown = (!immersion.covers_page()).then(|| {
            let (key, main) = match page {
                Page::Library(view) => Self::render_library_view(server, view, content, cx),
                Page::Settings(section) => (
                    ElementId::Name(section.entry_id().into()),
                    self.render_settings(section, server, content, cx),
                ),
            };
            Self::render_page_transition(key, main, cx)
        });
        let main = div()
            .id(PAGE_LAYER_ID)
            .test_support()
            .size_full()
            .opacity(1.0 - immersion.level())
            .children(shown);

        let (player_bar, sheet) = match content {
            LibraryContent::Ready(browser) => (browser.player_bar.clone(), browser.sheet(cx)),
            LibraryContent::Connecting | LibraryContent::Failed(_) => (None, Sheet::Closed),
        };

        div()
            .size_full()
            .flex()
            .child(Self::render_sidebar(page, content, immersion, cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .border_t_1()
                    .border_color(palette(cx).border)
                    .child(main)
                    .when_some(player_bar, |main, player_bar| {
                        main.child(Self::place_player(player_bar, sheet))
                    }),
            )
    }

    fn place_player(player_bar: Entity<PlayerBar>, sheet: Sheet) -> Div {
        match sheet {
            Sheet::Closed => div()
                .absolute()
                .bottom(px(PLAYER_BAR_INSET))
                .left(px(PLAYER_BAR_INSET))
                .right(px(PLAYER_BAR_INSET))
                .child(player_bar),
            Sheet::Open | Sheet::Closing => div().absolute().inset_0().child(player_bar),
        }
    }

    fn render_library_view(
        server: &Server,
        view: LibraryView,
        content: &LibraryContent,
        cx: &Context<Self>,
    ) -> (ElementId, AnyElement) {
        match content {
            LibraryContent::Ready(browser) => browser.shown_view(view).map_or_else(
                || (ElementId::Name(EMPTY_PAGE.into()), div().into_any_element()),
                |shown| (ElementId::View(shown.entity_id()), shown.into_any_element()),
            ),
            LibraryContent::Connecting => (
                ElementId::Name(CONNECTING_PAGE.into()),
                Self::render_placeholder(
                    view,
                    format!("{CONNECTING_LABEL} {}…", server.url.as_str()).into(),
                    false,
                    cx,
                ),
            ),
            LibraryContent::Failed(error) => (
                ElementId::Name(FAILED_PAGE.into()),
                Self::render_placeholder(view, error.to_string().into(), true, cx),
            ),
        }
    }

    fn render_placeholder(
        view: LibraryView,
        message: SharedString,
        failed: bool,
        cx: &App,
    ) -> AnyElement {
        div()
            .size_full()
            .p(px(PAGE_PADDING))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .bg(palette(cx).surface)
            .child(
                div()
                    .text_size(px(TITLE_SIZE))
                    .font_weight(FontWeight::BOLD)
                    .child(view.label()),
            )
            .child(
                div()
                    .text_size(px(BODY_SIZE))
                    .text_color(if failed {
                        palette(cx).danger_text
                    } else {
                        palette(cx).muted_text
                    })
                    .child(message),
            )
            .into_any_element()
    }
}
