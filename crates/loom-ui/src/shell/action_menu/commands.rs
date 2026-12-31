use loom_domain::Favorite;

use super::MenuTarget;
use crate::IconName;
use crate::keymap::{
    MENU_ADD_TO_PLAYLIST_KEY, MENU_ADD_TO_QUEUE_KEY, MENU_CHOOSE_PHOTO_KEY, MENU_FAVORITE_KEY,
    MENU_GO_TO_ALBUM_KEY, MENU_GO_TO_ARTIST_KEY, MENU_PLAY_KEY, MENU_PLAY_NEXT_KEY,
    MENU_REMOVE_KEY, MENU_REMOVE_PHOTO_KEY, MENU_SHARE_KEY, MENU_START_MIX_KEY, MenuKey,
};

const PLAY_LABEL: &str = "Play";
const PLAY_NEXT_LABEL: &str = "Play next";
const ADD_TO_QUEUE_LABEL: &str = "Add to queue";
pub(super) const ADD_TO_PLAYLIST_LABEL: &str = "Add to playlist";
pub(in crate::shell) const FAVORITE_LABEL: &str = "Add to favorites";
pub(in crate::shell) const UNFAVORITE_LABEL: &str = "Remove from favorites";
const GO_TO_ALBUM_LABEL: &str = "Go to album";
const GO_TO_ARTIST_LABEL: &str = "Go to artist";
const START_MIX_LABEL: &str = "Start mix";
const SHARE_LABEL: &str = "Share link";
const REMOVE_LABEL: &str = "Remove from playlist";
const CHOOSE_PHOTO_LABEL: &str = "Choose photo";
const REMOVE_PHOTO_LABEL: &str = "Remove photo";
const DELETE_PLAYLIST_LABEL: &str = "Delete playlist";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::shell) enum MenuCommand {
    Play,
    PlayNext,
    AddToQueue,
    AddToPlaylist,
    Favorite,
    GoToAlbum,
    GoToArtist,
    StartMix,
    Share,
    RemoveFromPlaylist,
    ChoosePhoto,
    RemovePhoto,
    DeletePlaylist,
}

impl MenuCommand {
    pub(super) fn available(target: &MenuTarget, sharing: bool) -> Vec<Self> {
        let always = [
            Self::Play,
            Self::PlayNext,
            Self::AddToQueue,
            Self::AddToPlaylist,
            Self::Favorite,
        ];
        let optional = [
            (Self::GoToAlbum, target.album().is_some()),
            (Self::GoToArtist, target.artist().is_some()),
            (Self::StartMix, matches!(target, MenuTarget::Track { .. })),
            (Self::Share, sharing),
            (Self::RemoveFromPlaylist, target.entry().is_some()),
        ];
        always
            .into_iter()
            .chain(
                optional
                    .into_iter()
                    .filter_map(|(command, shown)| shown.then_some(command)),
            )
            .collect()
    }

    pub(super) const fn label(self, favorite: Favorite) -> &'static str {
        match (self, favorite) {
            (Self::Play, _) => PLAY_LABEL,
            (Self::PlayNext, _) => PLAY_NEXT_LABEL,
            (Self::AddToQueue, _) => ADD_TO_QUEUE_LABEL,
            (Self::AddToPlaylist, _) => ADD_TO_PLAYLIST_LABEL,
            (Self::Favorite, Favorite::Unstarred) => FAVORITE_LABEL,
            (Self::Favorite, Favorite::Starred) => UNFAVORITE_LABEL,
            (Self::GoToAlbum, _) => GO_TO_ALBUM_LABEL,
            (Self::GoToArtist, _) => GO_TO_ARTIST_LABEL,
            (Self::StartMix, _) => START_MIX_LABEL,
            (Self::Share, _) => SHARE_LABEL,
            (Self::RemoveFromPlaylist, _) => REMOVE_LABEL,
            (Self::ChoosePhoto, _) => CHOOSE_PHOTO_LABEL,
            (Self::RemovePhoto, _) => REMOVE_PHOTO_LABEL,
            (Self::DeletePlaylist, _) => DELETE_PLAYLIST_LABEL,
        }
    }

    pub(super) const fn icon(self, favorite: Favorite) -> IconName {
        match (self, favorite) {
            (Self::Play, _) => IconName::Play,
            (Self::PlayNext, _) => IconName::Next,
            (Self::AddToQueue, _) => IconName::AddToQueue,
            (Self::AddToPlaylist, _) => IconName::Playlist,
            (Self::Favorite, Favorite::Unstarred) => IconName::Heart,
            (Self::Favorite, Favorite::Starred) => IconName::HeartFilled,
            (Self::GoToAlbum, _) => IconName::Album,
            (Self::GoToArtist, _) => IconName::Artist,
            (Self::StartMix, _) => IconName::Shuffle,
            (Self::Share, _) => IconName::Share,
            (Self::ChoosePhoto, _) => IconName::PaintBoard,
            (Self::RemoveFromPlaylist | Self::RemovePhoto | Self::DeletePlaylist, _) => {
                IconName::Delete
            }
        }
    }

    pub(super) const fn key(self) -> MenuKey {
        match self {
            Self::Play => MENU_PLAY_KEY,
            Self::PlayNext => MENU_PLAY_NEXT_KEY,
            Self::AddToQueue => MENU_ADD_TO_QUEUE_KEY,
            Self::AddToPlaylist => MENU_ADD_TO_PLAYLIST_KEY,
            Self::Favorite => MENU_FAVORITE_KEY,
            Self::GoToAlbum => MENU_GO_TO_ALBUM_KEY,
            Self::GoToArtist => MENU_GO_TO_ARTIST_KEY,
            Self::StartMix => MENU_START_MIX_KEY,
            Self::Share => MENU_SHARE_KEY,
            Self::RemoveFromPlaylist | Self::DeletePlaylist => MENU_REMOVE_KEY,
            Self::ChoosePhoto => MENU_CHOOSE_PHOTO_KEY,
            Self::RemovePhoto => MENU_REMOVE_PHOTO_KEY,
        }
    }

    pub(super) const fn is_destructive(self) -> bool {
        matches!(self, Self::RemoveFromPlaylist | Self::DeletePlaylist)
    }
}
