use std::sync::Arc;

use gpui_kit::{AppContext, Context, Entity, Subscription, Window};
use loom_domain::Server;

use super::AppShell;
use super::action_menu::ActionMenu;
use super::album_tile::OpenArtist;
use super::cover_cache::CoverCache;
use super::folder_view::FolderView;
use super::library_scan::{LibraryScan, ScanFinished};
use super::music_folders::MusicFolders;
use super::player_bar::PlayerBar;
use super::podcast_view::{EpisodeUnavailable, PodcastView};
use super::radio_view::RadioView;
use super::shares::{ShareEvent, Shares};
use crate::music_library::MusicLibrary;
use crate::settings_store::SettingsStore;

pub(super) struct LibraryExtras {
    pub(super) folders: Entity<MusicFolders>,
    pub(super) folder_view: Entity<FolderView>,
    pub(super) radio: Entity<RadioView>,
    pub(super) podcasts: Entity<PodcastView>,
    pub(super) shares: Entity<Shares>,
    pub(super) scan: Entity<LibraryScan>,
    _subscriptions: [Subscription; 5],
}

impl LibraryExtras {
    pub(super) fn new(
        (library, store, server): (&Arc<dyn MusicLibrary>, Arc<dyn SettingsStore>, &Server),
        (covers, player_bar, menu): (
            &Entity<CoverCache>,
            Option<&Entity<PlayerBar>>,
            &Entity<ActionMenu>,
        ),
        window: &Window,
        cx: &mut Context<AppShell>,
    ) -> Self {
        let scope = (server.id.clone(), server.music_folder.clone());
        let folders = cx.new(|cx| MusicFolders::new(Arc::clone(library), store, scope, cx));
        let folder_view = cx
            .new(|cx| FolderView::new(Arc::clone(library), covers, player_bar.cloned(), menu, cx));
        let radio = cx.new(|cx| RadioView::new(Arc::clone(library), player_bar.cloned(), cx));
        let podcasts = cx.new(|cx| PodcastView::new(Arc::clone(library), player_bar.cloned(), cx));
        let shares = cx.new(|cx| Shares::new(Arc::clone(library), cx));
        let sharing_menu = menu.clone();
        let scan = cx.new(|cx| LibraryScan::new(Arc::clone(library), cx));
        let subscriptions = [
            cx.subscribe(&folders, |shell, _, change, cx| {
                shell.change_library_scope(change, cx);
            }),
            cx.subscribe_in(
                &folder_view,
                window,
                |shell, _, OpenArtist(id), window, cx| {
                    shell.open_artist(id.clone(), window, cx);
                },
            ),
            cx.subscribe(&podcasts, |shell, _, EpisodeUnavailable(message), cx| {
                shell.show_notice(*message, cx);
            }),
            cx.subscribe(&shares, move |shell, _, event, cx| match event {
                ShareEvent::Available => sharing_menu.update(cx, |menu, _| menu.sharing = true),
                ShareEvent::Notice(message) => shell.show_notice(*message, cx),
            }),
            cx.subscribe(&scan, |shell, _, ScanFinished, cx| shell.reload_catalog(cx)),
        ];
        Self {
            folders,
            folder_view,
            radio,
            podcasts,
            shares,
            scan,
            _subscriptions: subscriptions,
        }
    }
}
