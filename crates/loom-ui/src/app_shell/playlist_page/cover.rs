use std::sync::Arc;

use gpui_kit::component::Icon;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::prelude::FluentBuilder;
use gpui_kit::{
    AnyElement, Context, Entity, Image, InteractiveElement, IntoElement, ObjectFit, ParentElement,
    PathPromptOptions, StatefulInteractiveElement, Styled, StyledImage, TestSupportExt, div, img,
    px, rgba,
};
use loom_domain::{CoverArtId, Track};

use super::PlaylistPage;
use crate::app_shell::album_tile::{TileShape, render_cover};
use crate::app_shell::custom_covers::CustomCovers;
use crate::assets::IconName;
use crate::theme::palette;

pub(in crate::app_shell) const COVER_ID: &str = "playlist-cover";
pub(in crate::app_shell) const REMOVE_PHOTO_ID: &str = "playlist-remove-photo";
const CHOOSE_PHOTO_LABEL: &str = "Choose photo";
const CHOOSE_PHOTO_PROMPT: &str = "Choose a playlist photo";
const REMOVE_PHOTO_LABEL: &str = "Remove photo";
const COVER_GROUP: &str = "playlist-cover";
const MOSAIC_TILES: usize = 4;
const MOSAIC_COLUMNS: usize = 2;

const COVER_SIZE: f32 = 160.0;
const COVER_RADIUS: f32 = 8.0;
const OVERLAY_TEXT_SIZE: f32 = 13.0;
const OVERLAY_BACKGROUND: u32 = 0x0000_0099;
const OVERLAY_TEXT: u32 = 0xffff_ffff;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;

pub(super) fn mosaic_covers(tracks: &[Track]) -> Vec<CoverArtId> {
    let mut covers = Vec::with_capacity(MOSAIC_TILES);
    for cover in tracks.iter().filter_map(|track| track.cover_art.as_ref()) {
        if !covers.contains(cover) {
            covers.push(cover.clone());
        }
        if covers.len() == MOSAIC_TILES {
            return covers;
        }
    }
    covers
}

impl PlaylistPage {
    #[must_use]
    pub(in crate::app_shell) fn with_custom_covers(
        mut self,
        custom_covers: Entity<CustomCovers>,
        cx: &mut Context<Self>,
    ) -> Self {
        let changed = cx.observe(&custom_covers, |_, _, cx| cx.notify());
        self.custom_covers = Some((custom_covers, changed));
        self
    }

    fn custom_cover(&self, cx: &mut Context<Self>) -> Option<Arc<Image>> {
        let (custom, _) = self.custom_covers.as_ref()?;
        custom.update(cx, |custom, cx| custom.cover(&self.id, cx))
    }

    pub(super) fn has_custom_cover(&self, cx: &Context<Self>) -> bool {
        self.custom_covers
            .as_ref()
            .is_some_and(|(custom, _)| custom.read(cx).has_custom(&self.id))
    }

    fn choose_cover(&self, cx: &mut Context<Self>) {
        let Some((custom, _)) = &self.custom_covers else {
            return;
        };
        let (custom, playlist) = (custom.clone(), self.id.clone());
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(CHOOSE_PHOTO_PROMPT.into()),
        });
        cx.spawn(async move |_, cx| {
            let path = match chosen.await {
                Ok(Ok(Some(mut paths))) => paths.pop(),
                Ok(Ok(None)) => None,
                Ok(Err(error)) => {
                    tracing::warn!(%error, "the photo picker failed");
                    None
                }
                Err(error) => {
                    tracing::debug!(%error, "the photo picker closed without an answer");
                    None
                }
            };
            let Some(path) = path else {
                return;
            };
            custom.update(cx, |_, cx| CustomCovers::choose_file(playlist, path, cx));
        })
        .detach();
    }

    fn remove_cover(&self, cx: &mut Context<Self>) {
        let Some((custom, _)) = &self.custom_covers else {
            return;
        };
        let playlist = self.id.clone();
        custom.update(cx, |custom, cx| custom.reset(playlist, cx));
    }

    pub(super) fn render_remove_photo(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        self.has_custom_cover(cx).then(|| {
            Button::new(REMOVE_PHOTO_ID)
                .ghost()
                .icon(Icon::empty().path(IconName::Delete.path()))
                .label(REMOVE_PHOTO_LABEL)
                .on_click(cx.listener(|page, _, _, cx| page.remove_cover(cx)))
        })
    }

    pub(super) fn render_cover_art(
        &self,
        server_cover: Option<&CoverArtId>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let art = match self.custom_cover(cx) {
            Some(image) => Self::render_single(Some(image), cx),
            None => match server_cover {
                Some(id) => {
                    let image = self.covers.update(cx, |covers, cx| covers.cover(id, cx));
                    Self::render_single(image, cx)
                }
                None => self.render_mosaic(cx),
            },
        };
        let editable = self.custom_covers.is_some();
        div()
            .id(COVER_ID)
            .test_support()
            .group(COVER_GROUP)
            .relative()
            .flex_none()
            .size(px(COVER_SIZE))
            .child(art)
            .when(editable, |cover| {
                cover
                    .cursor_pointer()
                    .on_click(cx.listener(|page, _, _, cx| page.choose_cover(cx)))
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(COVER_RADIUS))
                            .bg(rgba(OVERLAY_BACKGROUND))
                            .text_size(px(OVERLAY_TEXT_SIZE))
                            .text_color(rgba(OVERLAY_TEXT))
                            .opacity(HIDDEN)
                            .group_hover(COVER_GROUP, |overlay| overlay.opacity(SHOWN))
                            .child(CHOOSE_PHOTO_LABEL),
                    )
            })
            .into_any_element()
    }

    fn render_single(image: Option<Arc<Image>>, cx: &Context<Self>) -> AnyElement {
        render_cover(
            image,
            IconName::Playlist,
            px(COVER_SIZE),
            TileShape::Square,
            cx,
        )
        .into_any_element()
    }

    fn render_mosaic(&self, cx: &mut Context<Self>) -> AnyElement {
        let covers = mosaic_covers(self.tracks.read(cx).tracks());
        if covers.len() < MOSAIC_TILES {
            let first = covers
                .first()
                .and_then(|id| self.covers.update(cx, |covers, cx| covers.cover(id, cx)));
            return Self::render_single(first, cx);
        }
        let tile = COVER_SIZE / 2.0;
        let quadrants = covers
            .iter()
            .enumerate()
            .map(|(position, id)| {
                let image = self.covers.update(cx, |covers, cx| covers.cover(id, cx));
                let radius = px(COVER_RADIUS);
                let (top, left) = (position < MOSAIC_COLUMNS, position % MOSAIC_COLUMNS == 0);
                let corner = |element: gpui_kit::Div| match (top, left) {
                    (true, true) => element.rounded_tl(radius),
                    (true, false) => element.rounded_tr(radius),
                    (false, true) => element.rounded_bl(radius),
                    (false, false) => element.rounded_br(radius),
                };
                let cell = corner(div().size(px(tile)).bg(palette(cx).icon_surface));
                match image {
                    Some(image) => {
                        let picture = img(image).size_full().object_fit(ObjectFit::Cover);
                        let picture = match (top, left) {
                            (true, true) => picture.rounded_tl(radius),
                            (true, false) => picture.rounded_tr(radius),
                            (false, true) => picture.rounded_bl(radius),
                            (false, false) => picture.rounded_br(radius),
                        };
                        cell.child(picture)
                    }
                    None => cell,
                }
            })
            .collect::<Vec<_>>();
        div()
            .size(px(COVER_SIZE))
            .flex()
            .flex_wrap()
            .children(quadrants)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU64, Ordering};

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AnyWindowHandle, AppContext, Entity, TestAppContext};
    use loom_domain::{CoverArtId, PlaylistId, Track};

    use super::{REMOVE_PHOTO_ID, mosaic_covers};
    use crate::app_shell::custom_covers::CustomCovers;
    use crate::app_shell::library::LibraryContent;
    use crate::app_shell::playlist_page::PlaylistPage;
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, LONG_PLAYLIST, click, open_shell, saved_server,
    };
    use crate::app_shell::{AppShell, Screen};
    use crate::playlist_covers::PlaylistCovers;

    const PNG_IMAGE: &[u8] = b"\x89PNG\r\n\x1a\nchosen photo";
    const NOT_AN_IMAGE: &[u8] = b"just some text";
    const TEMPORARY_PREFIX: &str = "loom-playlist-photo";

    struct Opened {
        window: AnyWindowHandle,
        shell: Entity<AppShell>,
        connector: Arc<FakeConnector>,
        playlist: PlaylistId,
    }

    impl Opened {
        fn new(cx: &mut TestAppContext, connector: FakeConnector) -> Option<Self> {
            let connector = Arc::new(connector);
            let server = saved_server().ok()?;
            let (window, shell) = open_shell(cx, Arc::clone(&connector), Some(server)).ok()?;
            cx.run_until_parked();
            let playlist = PlaylistId::try_from(format!("playlist-{LONG_PLAYLIST}")).ok()?;
            let id = playlist.clone();
            let opened = cx.update_window(window, |_, window, cx| {
                shell.update(cx, |shell, cx| shell.open_playlist(id, window, cx));
            });
            assert!(opened.is_ok(), "the playlist opens");
            cx.run_until_parked();
            let opened = Self {
                window,
                shell,
                connector,
                playlist,
            };
            opened.render(cx);
            Some(opened)
        }

        fn render(&self, cx: &mut TestAppContext) {
            let rendered = cx.update_window(self.window, |_, window, cx| window.render_frame(cx));
            assert!(rendered.is_ok(), "the window renders");
            cx.run_until_parked();
        }

        fn parts(
            &self,
            cx: &TestAppContext,
        ) -> Option<(Entity<PlaylistPage>, Entity<CustomCovers>)> {
            cx.read(|cx| match &self.shell.read(cx).screen {
                Screen::Library {
                    content: LibraryContent::Ready(browser),
                    ..
                } => Some((
                    browser.playlist.as_ref()?.0.clone(),
                    browser.custom_covers.clone(),
                )),
                Screen::Library { .. } | Screen::Connect(_) => None,
            })
        }

        fn apply(&self, cx: &mut TestAppContext, image: &[u8]) {
            let Some((_, custom)) = self.parts(cx) else {
                return;
            };
            let (playlist, image) = (self.playlist.clone(), image.to_vec());
            cx.update(|cx| custom.update(cx, |custom, cx| custom.apply(playlist, image, cx)));
            cx.run_until_parked();
            self.render(cx);
        }

        fn has_custom(&self, cx: &TestAppContext) -> bool {
            self.parts(cx).is_some_and(|(page, _)| {
                cx.read(|cx| {
                    page.read(cx)
                        .custom_covers
                        .as_ref()
                        .is_some_and(|(custom, _)| custom.read(cx).has_custom(&self.playlist))
                })
            })
        }

        fn notice(&self, cx: &TestAppContext) -> Option<String> {
            cx.read(|cx| {
                self.shell
                    .read(cx)
                    .notice
                    .as_ref()
                    .map(|notice| notice.message.to_string())
            })
        }

        fn shows_remove_button(&self, cx: &mut TestAppContext) -> bool {
            cx.update_window(self.window, |_, window, cx| {
                window.render_frame(cx);
                window.try_find(REMOVE_PHOTO_ID).is_some()
            })
            .unwrap_or_default()
        }
    }

    #[gpui::test]
    fn a_chosen_image_is_saved_and_shown(cx: &mut TestAppContext) {
        let opened = Opened::new(cx, FakeConnector::default());
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };
        assert!(!opened.shows_remove_button(cx));

        opened.apply(cx, PNG_IMAGE);

        assert!(opened.has_custom(cx));
        assert!(opened.shows_remove_button(cx));
        assert_eq!(
            opened
                .connector
                .playlist_covers
                .saved(&opened.playlist)
                .as_deref(),
            Some(PNG_IMAGE)
        );
    }

    #[gpui::test]
    fn a_file_that_is_not_an_image_is_rejected_with_a_notice(cx: &mut TestAppContext) {
        let opened = Opened::new(cx, FakeConnector::default());
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };

        opened.apply(cx, NOT_AN_IMAGE);

        assert!(!opened.has_custom(cx));
        assert_eq!(
            opened.connector.playlist_covers.saved(&opened.playlist),
            None
        );
        assert!(
            opened
                .notice(cx)
                .is_some_and(|notice| notice.contains("image"))
        );
    }

    #[gpui::test]
    fn removing_the_photo_forgets_it(cx: &mut TestAppContext) {
        let opened = Opened::new(cx, FakeConnector::default());
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };
        opened.apply(cx, PNG_IMAGE);

        assert!(click(cx, opened.window, REMOVE_PHOTO_ID).is_some());
        opened.render(cx);

        assert!(!opened.has_custom(cx));
        assert!(!opened.shows_remove_button(cx));
        assert_eq!(
            opened.connector.playlist_covers.saved(&opened.playlist),
            None
        );
    }

    #[gpui::test]
    fn a_saved_photo_shows_when_the_playlist_opens(cx: &mut TestAppContext) {
        let connector = FakeConnector::default();
        let saved = PlaylistId::try_from(format!("playlist-{LONG_PLAYLIST}"))
            .map(|playlist| connector.playlist_covers.save(&playlist, PNG_IMAGE));
        assert!(matches!(saved, Ok(Ok(()))), "the photo is saved first");

        let opened = Opened::new(cx, connector);
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };

        assert!(opened.has_custom(cx));
    }

    #[gpui::test]
    fn choosing_a_file_reads_it_from_disk(cx: &mut TestAppContext) {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let opened = Opened::new(cx, FakeConnector::default());
        assert!(opened.is_some(), "the playlist opens");
        let Some(opened) = opened else { return };
        let Some((_, custom)) = opened.parts(cx) else {
            return;
        };
        let path = std::env::temp_dir().join(format!(
            "{TEMPORARY_PREFIX}-{}-{}.png",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        assert!(std::fs::write(&path, PNG_IMAGE).is_ok());

        let (playlist, chosen) = (opened.playlist.clone(), path.clone());
        cx.update(|cx| custom.update(cx, |_, cx| CustomCovers::choose_file(playlist, chosen, cx)));
        cx.run_until_parked();
        let removed = std::fs::remove_file(&path);

        assert!(removed.is_ok());
        assert_eq!(
            opened
                .connector
                .playlist_covers
                .saved(&opened.playlist)
                .as_deref(),
            Some(PNG_IMAGE)
        );
    }

    fn track_with_cover(index: usize, cover: &str) -> Option<Track> {
        let mut track = FakeLibrary::playlist_track(0, index).ok()?;
        track.cover_art = CoverArtId::try_from(cover).ok();
        Some(track)
    }

    #[test]
    fn the_mosaic_uses_the_first_four_different_covers() {
        let tracks = ["a", "a", "b", "c", "b", "d", "e"]
            .iter()
            .enumerate()
            .filter_map(|(index, cover)| track_with_cover(index, cover))
            .collect::<Vec<_>>();

        let covers = mosaic_covers(&tracks)
            .iter()
            .map(|cover| cover.as_ref().to_owned())
            .collect::<Vec<_>>();

        assert_eq!(covers, ["a", "b", "c", "d"]);
    }

    #[test]
    fn tracks_without_covers_give_an_empty_mosaic() {
        let tracks = (0..3)
            .filter_map(|index| FakeLibrary::playlist_track(0, index).ok())
            .map(|mut track| {
                track.cover_art = None;
                track
            })
            .collect::<Vec<_>>();

        assert_eq!(mosaic_covers(&tracks), Vec::<CoverArtId>::new());
    }
}
