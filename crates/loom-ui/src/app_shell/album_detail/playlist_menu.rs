use gpui_kit::component::Icon;
use gpui_kit::component::button::Button;
use gpui_kit::component::menu::{ContextMenuExt, DropdownMenu};
use gpui_kit::{AnyElement, Entity, IntoElement};
use loom_domain::AlbumId;

use super::{AlbumPage, AlbumState};
use crate::app_shell::playlists::{
    ADD_TO_PLAYLIST_LABEL, Playlists, TrackSource, add_to_playlist_menu, playlist_items,
};
use crate::assets::IconName;

pub(super) const ADD_TO_PLAYLIST_ID: &str = "album-add-to-playlist";

impl AlbumPage {
    #[must_use]
    pub(in crate::app_shell) fn with_playlists(mut self, playlists: Entity<Playlists>) -> Self {
        self.playlists = Some(playlists);
        self
    }

    pub(super) fn with_track_menu<E: ContextMenuExt + IntoElement + 'static>(
        &self,
        element: E,
        index: usize,
    ) -> AnyElement {
        let track = match &self.state {
            AlbumState::Ready(album) => album.tracks.get(index).map(|track| track.id.clone()),
            AlbumState::Loading | AlbumState::Failed => None,
        };
        let Some((playlists, track)) = self.playlists.clone().zip(track) else {
            return element.into_any_element();
        };
        let source = TrackSource::Tracks(vec![track]);
        element
            .context_menu(move |menu, window, cx| {
                add_to_playlist_menu(menu, &playlists, &source, window, cx)
            })
            .into_any_element()
    }

    pub(super) fn render_add_to_playlist(&self, album: &AlbumId) -> Option<AnyElement> {
        let playlists = self.playlists.clone()?;
        let source = TrackSource::Album(album.clone());
        Some(
            Button::new(ADD_TO_PLAYLIST_ID)
                .outline()
                .icon(Icon::empty().path(IconName::Add.path()))
                .label(ADD_TO_PLAYLIST_LABEL)
                .dropdown_menu(move |menu, _, cx| playlist_items(menu, &playlists, &source, cx))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, ElementId, TestAppContext};

    use super::ADD_TO_PLAYLIST_ID;
    use crate::app_shell::album_detail::track_id;
    use crate::app_shell::test_support::{
        FEATURED_ARTIST, FEATURING_TRACK, OpenedAlbum, TRACKS_PER_ALBUM, open_first_album,
    };

    const MENU_ID: &str = "popup-menu";
    const SUBMENU_ID: &str = "submenu";
    const ADD_TO_PLAYLIST_ITEM: usize = 0;
    const TARGET_PLAYLIST: usize = 1;
    const TARGET_PLAYLIST_NAME: &str = "Playlist 1";
    const PICKED_TRACK: usize = 3;

    fn act(
        opened: &OpenedAlbum,
        cx: &mut TestAppContext,
        act: impl FnOnce(&mut gpui::Window, &mut gpui::App),
    ) {
        let acted = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            act(window, cx);
        });
        assert!(acted.is_ok(), "the window is open");
        cx.run_until_parked();
    }

    fn stored_titles(opened: &OpenedAlbum) -> Vec<String> {
        opened
            .connector
            .library
            .stored_playlists()
            .into_iter()
            .find(|detail| detail.playlist.name == TARGET_PLAYLIST_NAME)
            .map_or_else(Vec::new, |detail| {
                detail.tracks.into_iter().map(|track| track.title).collect()
            })
    }

    fn open(cx: &mut TestAppContext) -> Option<(OpenedAlbum, Vec<String>)> {
        let opened = open_first_album(cx)?;
        let before = stored_titles(&opened);
        Some((opened, before))
    }

    fn album_titles() -> Vec<String> {
        (0..TRACKS_PER_ALBUM)
            .map(|number| {
                if number == FEATURING_TRACK {
                    format!("Track {number} (Feat. {FEATURED_ARTIST})")
                } else {
                    format!("Track {number}")
                }
            })
            .collect()
    }

    #[gpui::test]
    fn right_clicking_a_song_adds_it_to_a_playlist(cx: &mut TestAppContext) {
        let opened = open(cx);
        assert!(opened.is_some(), "the album opens");
        let Some((opened, before)) = opened else {
            return;
        };
        let row: ElementId = track_id(PICKED_TRACK).into();

        act(&opened, cx, |window, cx| window.right_click(row, cx));
        act(&opened, cx, |window, cx| {
            window.within(MENU_ID).hover(ADD_TO_PLAYLIST_ITEM, cx);
        });
        act(&opened, cx, |window, cx| {
            window
                .within(SUBMENU_ID)
                .within(MENU_ID)
                .click(TARGET_PLAYLIST, cx);
        });

        let mut expected = before;
        expected.push(format!("Track {PICKED_TRACK}"));
        assert_eq!(stored_titles(&opened), expected);
    }

    #[gpui::test]
    fn the_header_button_adds_the_whole_album_to_a_playlist(cx: &mut TestAppContext) {
        let opened = open(cx);
        assert!(opened.is_some(), "the album opens");
        let Some((opened, before)) = opened else {
            return;
        };

        act(&opened, cx, |window, cx| {
            window.click(ADD_TO_PLAYLIST_ID, cx);
        });
        act(&opened, cx, |window, cx| {
            window.within(MENU_ID).click(TARGET_PLAYLIST, cx);
        });

        let mut expected = before;
        expected.extend(album_titles());
        assert_eq!(stored_titles(&opened), expected);
    }
}
