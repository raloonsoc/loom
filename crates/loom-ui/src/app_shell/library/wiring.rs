use super::{LibraryContent, Wired};
use crate::app_shell::AppShell;
use crate::app_shell::action_menu::{ActionMenu, MenuRequest, MenuServices};
use crate::app_shell::album_filter::OpenAlbumFilter;
use crate::app_shell::album_grid::{AlbumGrid, AlbumSortChanged, OpenAlbum};
use crate::app_shell::album_tile::OpenArtist;
use crate::app_shell::annotation_sync::AnnotationSync;
use crate::app_shell::artist_grid::ArtistGrid;
use crate::app_shell::browse_list::BrowseList;
use crate::app_shell::command_palette::{CommandPalette, PaletteServices};
use crate::app_shell::cover_cache::CoverCache;
use crate::app_shell::custom_covers::{CoverRejected, CustomCovers};
use crate::app_shell::favorites::FavoritesView;
use crate::app_shell::home::{HomePage, HomeServices, SeeAll};
use crate::app_shell::instant_mix::{InstantMix, MixUnavailable};
use crate::app_shell::media_bridge::MediaBridge;
use crate::app_shell::player_bar::{
    MediaChanged, ModesChanged, OutputChosen, PlayerBar, SheetChanged, VolumeChanged,
};
use crate::app_shell::playlist_shelf::{OpenPlaylist, PlaylistShelf};
use crate::app_shell::playlists::{PlaylistEvent, Playlists};
use crate::lyrics_index::LyricsIndex;
use crate::music_library::MusicLibrary;
use crate::playlist_covers::PlaylistCovers;
use gpui_kit::AppContext;
use gpui_kit::{Context, Entity, Subscription, Window};
use loom_domain::{MediaControlRequest, Server, Settings};
use std::sync::Arc;

impl LibraryContent {
    pub(super) fn album_grid(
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

    pub(super) fn custom_covers(
        playlist_covers: Arc<dyn PlaylistCovers>,
        cx: &mut Context<AppShell>,
    ) -> (Entity<CustomCovers>, Subscription) {
        let custom_covers = cx.new(|_| CustomCovers::new(playlist_covers));
        let rejected = cx.subscribe(&custom_covers, |shell, _, CoverRejected(message), cx| {
            shell.show_notice(*message, cx);
        });
        (custom_covers, rejected)
    }

    pub(super) fn instant_mix(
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

    pub(super) fn artist_grid(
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

    pub(super) fn player_events(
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

    pub(super) fn browse_lists(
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

    pub(super) fn action_menu(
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

    pub(super) fn playlists(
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

    pub(super) fn favorites(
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

    pub(super) fn home(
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

    pub(super) fn finders(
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

    pub(super) fn palette(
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
