use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{
    AppContext, Context, InteractiveElement, IntoElement, ParentElement,
    StatefulInteractiveElement, Styled, Task, TestSupportExt, Window, div, px,
};
use loom_domain::{Bookmark, BookmarkChange, Track};
use loom_subsonic::SubsonicError;

use super::PlayerBar;
use crate::app_shell::album_detail::format_duration;
use crate::theme::palette;

pub(in crate::app_shell) const RESUME_ID: &str = "player-resume";
const RESUME_LABEL: &str = "Resume at";
const RESUME_HEIGHT: f32 = 24.0;
const RESUME_PADDING_X: f32 = 10.0;
const RESUME_RADIUS: f32 = 12.0;
const RESUME_TEXT_SIZE: f32 = 11.0;

#[derive(Default)]
pub(super) struct Bookmarks {
    refused: bool,
    pub(super) offer: Option<Bookmark>,
    lookup: Option<Task<()>>,
    writing: Option<Task<()>>,
}

impl PlayerBar {
    pub(super) fn leave_bookmarked_track(&mut self, cx: &mut Context<Self>) {
        self.bookmarks.offer = None;
        self.bookmark_position(cx);
    }

    pub(super) fn bookmark_position(&mut self, cx: &mut Context<Self>) {
        let Some(change) = self
            .current()
            .and_then(|track| BookmarkChange::leaving(track, self.position))
        else {
            return;
        };
        self.write_bookmark(change, cx);
    }

    pub(super) fn offer_resume(&mut self, cx: &mut Context<Self>) {
        self.bookmarks.offer = None;
        let Some(track) = self
            .current()
            .filter(|track| track.is_bookmarkable())
            .cloned()
        else {
            return;
        };
        if self.bookmarks.refused {
            return;
        }
        let library = Arc::clone(&self.library);
        self.bookmarks.lookup = Some(cx.spawn(async move |bar, cx| {
            let result = cx
                .background_spawn(async move { library.bookmarks() })
                .await;
            if bar
                .update(cx, |bar, cx| bar.finish_lookup(&track, result, cx))
                .is_err()
            {
                tracing::debug!("the player bar closed before the bookmarks loaded");
            }
        }));
    }

    fn finish_lookup(
        &mut self,
        track: &Track,
        result: Result<Vec<Bookmark>, SubsonicError>,
        cx: &mut Context<Self>,
    ) {
        let bookmarks = match result {
            Ok(bookmarks) => bookmarks,
            Err(error) => {
                tracing::debug!(%error, "the server does not keep bookmarks");
                self.bookmarks.refused = true;
                return;
            }
        };
        if self.now.as_ref() != Some(&track.id) {
            return;
        }
        self.bookmarks.offer = bookmarks
            .into_iter()
            .find(|bookmark| bookmark.track == track.id && track.resumes_at(bookmark.position));
        cx.notify();
    }

    pub(super) fn resume_from_bookmark(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(bookmark) = self.bookmarks.offer.take() else {
            return;
        };
        self.seek_to(bookmark.position, window, cx);
    }

    fn write_bookmark(&mut self, change: BookmarkChange, cx: &Context<Self>) {
        if self.bookmarks.refused {
            return;
        }
        let library = Arc::clone(&self.library);
        let previous = self.bookmarks.writing.take();
        self.bookmarks.writing = Some(cx.background_spawn(async move {
            if let Some(previous) = previous {
                previous.await;
            }
            let written = match &change {
                BookmarkChange::Save(bookmark) => library.save_bookmark(bookmark),
                BookmarkChange::Delete(track) => library.delete_bookmark(track),
            };
            if let Err(error) = written {
                tracing::debug!(%error, "could not update the bookmark");
            }
        }));
    }

    pub(super) fn render_resume_offer(&self, cx: &Context<Self>) -> Option<impl IntoElement> {
        let position: Duration = self.bookmarks.offer.as_ref()?.position;
        let theme = palette(cx);
        Some(
            div()
                .id(RESUME_ID)
                .test_support()
                .flex_none()
                .h(px(RESUME_HEIGHT))
                .px(px(RESUME_PADDING_X))
                .flex()
                .items_center()
                .rounded(px(RESUME_RADIUS))
                .bg(theme.icon_surface)
                .text_size(px(RESUME_TEXT_SIZE))
                .cursor_pointer()
                .hover(move |style| style.bg(theme.hover_background))
                .on_click(cx.listener(|bar, _, window, cx| bar.resume_from_bookmark(window, cx)))
                .child(format!("{RESUME_LABEL} {}", format_duration(position))),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use gpui_kit as gpui;
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, Entity, TestAppContext};
    use loom_audio::Command;
    use loom_domain::{AlbumId, Bookmark, PlaybackEvent, PlaybackState, TrackId};

    use super::RESUME_ID;
    use crate::app_shell::player_bar::PlayerBar;
    use crate::app_shell::player_bar::tests::{deliver, last_command, player_bar};
    use crate::app_shell::test_support::{
        FakeConnector, FakeLibrary, OpenedAlbum, click, open_first_album_from,
    };

    const MIX_ALBUM: &str = "album-0";
    const MIX: &str = "album-0-track-0";
    const MIX_LENGTH: Duration = Duration::from_hours(2);
    const STOPPED_AT: Duration = Duration::from_secs(47 * 60 + 10);
    const AT_THE_END: Duration = Duration::from_hours(2);

    fn play_mix(
        library: FakeLibrary,
        cx: &mut TestAppContext,
    ) -> Option<(OpenedAlbum, Entity<PlayerBar>)> {
        let opened = open_first_album_from(cx, Arc::new(FakeConnector::with_library(library)))?;
        let mut mix = FakeLibrary::tracks(&AlbumId::try_from(MIX_ALBUM).ok()?)
            .ok()?
            .into_iter()
            .next()?;
        mix.duration = Some(MIX_LENGTH);
        let bar = player_bar(&opened, cx)?;
        cx.update(|cx| bar.update(cx, |bar, _| bar.play(vec![mix], 0)));
        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::TrackStarted(TrackId::try_from(MIX).ok()?),
                PlaybackEvent::StateChanged(PlaybackState::Playing),
            ],
        );
        Some((opened, bar))
    }

    fn saved(opened: &OpenedAlbum) -> Vec<Bookmark> {
        opened.connector.library.extras.saved_bookmarks()
    }

    fn mix_at(position: Duration) -> Option<Bookmark> {
        Some(Bookmark {
            track: TrackId::try_from(MIX).ok()?,
            position,
        })
    }

    #[gpui::test]
    fn pausing_a_long_mix_bookmarks_the_position(cx: &mut TestAppContext) {
        let started = play_mix(FakeLibrary::default(), cx);
        assert!(started.is_some(), "the mix plays");
        let Some((opened, _)) = started else { return };

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::Progress {
                    position: STOPPED_AT,
                },
                PlaybackEvent::StateChanged(PlaybackState::Paused),
            ],
        );

        assert_eq!(
            saved(&opened),
            mix_at(STOPPED_AT).into_iter().collect::<Vec<_>>()
        );
    }

    #[gpui::test]
    fn replaying_a_bookmarked_mix_offers_to_resume_there(cx: &mut TestAppContext) {
        let library = mix_at(STOPPED_AT).map(FakeLibrary::with_bookmark);
        let started = library.and_then(|library| play_mix(library, cx));
        assert!(started.is_some(), "the mix plays");
        let Some((opened, bar)) = started else { return };

        let offer = cx.read(|cx| bar.read(cx).bookmarks.offer.clone());
        assert_eq!(offer, mix_at(STOPPED_AT));

        assert!(click(cx, opened.window, RESUME_ID).is_some());

        assert_eq!(last_command(&opened), Some(Command::Seek(STOPPED_AT)));
        let offer = cx.read(|cx| bar.read(cx).bookmarks.offer.clone());
        assert_eq!(offer, None);
    }

    #[gpui::test]
    fn finishing_a_mix_removes_its_bookmark(cx: &mut TestAppContext) {
        let library = mix_at(STOPPED_AT).map(FakeLibrary::with_bookmark);
        let started = library.and_then(|library| play_mix(library, cx));
        assert!(started.is_some(), "the mix plays");
        let Some((opened, _)) = started else { return };

        deliver(
            &opened,
            cx,
            vec![
                PlaybackEvent::Progress {
                    position: AT_THE_END,
                },
                PlaybackEvent::QueueFinished,
            ],
        );

        assert_eq!(saved(&opened), Vec::new());
    }

    #[gpui::test]
    fn a_server_without_bookmarks_offers_nothing(cx: &mut TestAppContext) {
        let started = play_mix(FakeLibrary::without_bookmarks(), cx);
        assert!(started.is_some(), "the mix plays");
        let Some((opened, _)) = started else { return };

        let shown = cx.update_window(opened.window, |_, window, cx| {
            window.render_frame(cx);
            window.try_find(RESUME_ID).is_some()
        });

        assert_eq!(shown.ok(), Some(false));
    }
}
