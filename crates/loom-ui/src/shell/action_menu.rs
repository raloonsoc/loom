mod commands;
mod keys;
mod library;
mod playlist;
mod view;

#[cfg(test)]
mod tests;

use loom_domain::{Album, AlbumId, ArtistId, CoverArtId, Favorite, PlaylistId, ShareTarget, Track};
use loom_subsonic::StarTarget;
use rune::Tx;

use super::instant_mix::MixSeed;
use super::playlist_page::PLAYLIST_CHANGED_NOTICE;
use super::playlists::TrackSource;
use super::track_table::{TableEdit, TrackListing};
use super::{PageId, Shell};

pub(in crate::shell) use commands::{FAVORITE_LABEL, UNFAVORITE_LABEL};

pub(in crate::shell) use commands::MenuCommand;
pub(in crate::shell) use playlist::{PlaylistPhoto, PlaylistTarget};
pub(super) use view::MENU_KEY;
pub(super) use view::render;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistEntry {
    pub playlist: PlaylistId,
    pub index: usize,
    pub listing: TrackListing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuTarget {
    Track {
        track: Box<Track>,
        entry: Option<PlaylistEntry>,
    },
    Album(Box<Album>),
}

impl MenuTarget {
    #[must_use]
    pub fn track(track: Track) -> Self {
        Self::Track {
            track: Box::new(track),
            entry: None,
        }
    }

    pub(in crate::shell) fn star_target(&self) -> StarTarget {
        match self {
            Self::Track { track, .. } => StarTarget::Track(track.id.clone()),
            Self::Album(album) => StarTarget::Album(album.id.clone()),
        }
    }

    pub(in crate::shell) fn favorite(&self) -> Favorite {
        match self {
            Self::Track { track, .. } => track.favorite,
            Self::Album(album) => album.favorite,
        }
    }

    fn album(&self) -> Option<&AlbumId> {
        match self {
            Self::Track { track, .. } => track.album_id.as_ref(),
            Self::Album(_) => None,
        }
    }

    fn artist(&self) -> Option<&ArtistId> {
        match self {
            Self::Track { track, .. } => track.artists.primary_id(),
            Self::Album(album) => album.artists.primary_id(),
        }
    }

    fn entry(&self) -> Option<&PlaylistEntry> {
        match self {
            Self::Track { entry, .. } => entry.as_ref(),
            Self::Album(_) => None,
        }
    }

    fn share_target(&self) -> ShareTarget {
        match self {
            Self::Track { track, .. } => ShareTarget::Track(track.id.clone()),
            Self::Album(album) => ShareTarget::Album(album.id.clone()),
        }
    }

    fn cover_art(&self) -> Option<&CoverArtId> {
        match self {
            Self::Track { track, .. } => track.cover_art.as_ref(),
            Self::Album(album) => album.cover_art.as_ref(),
        }
    }

    fn source(&self) -> TrackSource {
        match self {
            Self::Track { track, .. } => TrackSource::Tracks(vec![track.id.clone()]),
            Self::Album(album) => TrackSource::Album(album.id.clone()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuPage {
    Actions,
    Playlists,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Subject {
    Music(MenuTarget),
    Playlist(Box<PlaylistTarget>),
}

impl Subject {
    fn commands(&self, sharing: bool) -> Vec<MenuCommand> {
        match self {
            Self::Music(target) => MenuCommand::available(target, sharing),
            Self::Playlist(target) => target.commands(),
        }
    }

    fn cover_art(&self) -> Option<&CoverArtId> {
        match self {
            Self::Music(target) => target.cover_art(),
            Self::Playlist(target) => target.playlist.cover_art.as_ref(),
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct OpenMenu {
    owner: PageId,
    subject: Subject,
    at: (f32, f32),
    page: MenuPage,
    highlighted: Option<usize>,
}

impl Shell {
    pub fn open_action_menu(&mut self, target: MenuTarget, at: (f32, f32), tx: &mut Tx) {
        self.open_menu(Subject::Music(target), at, tx);
    }

    fn open_menu(&mut self, subject: Subject, at: (f32, f32), tx: &mut Tx) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        self.close_sort_menu();
        self.action_menu = Some(OpenMenu {
            owner,
            subject,
            at,
            page: MenuPage::Actions,
            highlighted: None,
        });
        tx.focus(MENU_KEY, false);
    }

    pub fn close_action_menu(&mut self) {
        self.action_menu = None;
    }

    #[cfg(test)]
    pub(in crate::shell) fn menu_target(&self) -> Option<MenuTarget> {
        match &self.current_menu()?.subject {
            Subject::Music(target) => Some(target.clone()),
            Subject::Playlist(_) => None,
        }
    }

    fn current_menu(&self) -> Option<&OpenMenu> {
        self.action_menu
            .as_ref()
            .filter(|menu| self.browser_owned(menu.owner).is_some())
    }

    fn menu_back(&mut self) {
        if let Some(menu) = &mut self.action_menu
            && menu.page == MenuPage::Playlists
        {
            menu.page = MenuPage::Actions;
            menu.highlighted = None;
            return;
        }
        self.close_action_menu();
    }

    fn run_menu_command(&mut self, command: MenuCommand, tx: &mut Tx) {
        let Some(menu) = self.current_menu() else {
            return;
        };
        let Some(browser) = self.browser_owned(menu.owner) else {
            return;
        };
        if !menu
            .subject
            .commands(browser.extras.shares.available())
            .contains(&command)
        {
            return;
        }
        if command == MenuCommand::AddToPlaylist {
            if let Some(menu) = &mut self.action_menu {
                menu.page = MenuPage::Playlists;
                menu.highlighted = None;
            }
            return;
        }
        let menu = menu.clone();
        self.close_action_menu();
        match &menu.subject {
            Subject::Music(target) => self.run_music_command(target.clone(), command),
            Subject::Playlist(target) => self.run_playlist_command(&menu, target, command, tx),
        }
    }

    fn run_music_command(&mut self, target: MenuTarget, command: MenuCommand) {
        match command {
            MenuCommand::Play | MenuCommand::PlayNext | MenuCommand::AddToQueue => {
                self.play_menu_target(target, command);
            }
            MenuCommand::Favorite => self.toggle_menu_favorite(&target),
            MenuCommand::GoToAlbum => {
                if let Some(album) = target.album() {
                    self.open_album(album.clone());
                }
            }
            MenuCommand::GoToArtist => {
                if let Some(artist) = target.artist() {
                    self.open_artist(artist.clone());
                }
            }
            MenuCommand::StartMix => {
                if let MenuTarget::Track { track, .. } = target {
                    self.start_mix(MixSeed::Track(track));
                }
            }
            MenuCommand::Share => self.create_share(target.share_target()),
            MenuCommand::RemoveFromPlaylist => {
                if let Some(entry) = target.entry() {
                    self.remove_menu_playlist_entry(entry);
                }
            }
            MenuCommand::AddToPlaylist
            | MenuCommand::ChoosePhoto
            | MenuCommand::RemovePhoto
            | MenuCommand::DeletePlaylist => {}
        }
    }

    fn remove_menu_playlist_entry(&mut self, entry: &PlaylistEntry) {
        let open = self
            .browser()
            .and_then(|browser| browser.playlist.as_ref())
            .filter(|page| page.playlist == entry.playlist)
            .map(|page| page.tracks.listing());
        let Some(listing) = open else {
            return;
        };
        if !listing.is_same_up_to(entry.index, &entry.listing) {
            self.show_notice(PLAYLIST_CHANGED_NOTICE);
            return;
        }
        self.edit_open_playlist(TableEdit::Remove(entry.index));
    }
}
