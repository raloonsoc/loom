use std::sync::Arc;

use gpui_kit::{AnyView, App, AppContext, Context, Entity, Subscription, Task, Window};
use loom_domain::{Server, Settings};

use super::action_menu::{ActionMenu, MenuServices};
use super::album_detail::AlbumPage;
use super::album_grid::AlbumGrid;
use super::annotation_sync::AnnotationSync;
use super::artist_grid::ArtistGrid;
use super::artist_page::ArtistPage;
use super::browse_list::BrowseList;
use super::command_palette::CommandPalette;
use super::cover_cache::CoverCache;
use super::custom_covers::CustomCovers;
use super::favorites::FavoritesView;
use super::home::HomePage;
use super::instant_mix::InstantMix;
use super::library_extras::LibraryExtras;
use super::media_bridge::MediaBridge;
use super::player_bar::{PlayerBar, PlayerPreferences, PlayerServices, Sheet};
use super::playlist_page::PlaylistPage;
use super::playlist_shelf::PlaylistShelf;
use super::playlists::Playlists;
use super::scrobble_sync::ScrobbleSync;
use super::sidebar::LibraryView;
use super::{AppShell, Screen};
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playback::Playback;
use crate::scrobble_backlog::ScrobbleBacklog;
use crate::server_connector::{ConnectError, ServerConnector, Session};
use crate::settings_store::SettingsStore;

mod render;
mod wiring;

type Wired<T, const N: usize> = (Entity<T>, [Subscription; N]);

pub(super) const PAGE_LAYER_ID: &str = "page-layer";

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
}
