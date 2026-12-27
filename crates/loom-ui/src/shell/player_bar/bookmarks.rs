use std::sync::Arc;
use std::time::Duration;

use loom_audio::Command;
use loom_domain::{Bookmark, BookmarkChange, Track};
use loom_subsonic::SubsonicError;
use rune::{Cursor, El, Spring, Tx, row, text};

use super::super::library::PageId;
use super::{Player, Shell, format_duration};
use crate::background::{Change, Task};
use crate::theme::gpui_text_style;
use crate::{MusicLibrary, Palette};

pub(in crate::shell) const RESUME_ID: &str = "player-resume";
pub(in crate::shell) const BOOKMARK_LOOKUP_TASK: &str = "loom-player-bookmarks";
const RESUME_LABEL: &str = "Resume at";
const RESUME_HEIGHT: f32 = 24.0;
const RESUME_PADDING_X: f32 = 10.0;
const RESUME_RADIUS: f32 = 12.0;
const RESUME_TEXT_SIZE: f32 = 11.0;
const NORMAL: f32 = 400.0;

#[derive(Default)]
pub(super) struct Bookmarks {
    refused: bool,
    pub(super) offer: Option<Bookmark>,
    lookup: Option<Task>,
}

impl Player {
    pub(super) fn leave_bookmarked_track(&mut self) {
        self.bookmarks.offer = None;
        self.bookmark_position();
    }

    pub(super) fn bookmark_position(&mut self) {
        let Some(change) = self
            .now
            .as_ref()
            .and_then(|id| self.tracks.get(id))
            .and_then(|track| BookmarkChange::leaving(track, self.position))
        else {
            return;
        };
        self.write_bookmark(change);
    }

    pub(super) fn offer_resume(&mut self) {
        self.bookmarks.offer = None;
        let Some(track) = self
            .now
            .as_ref()
            .and_then(|id| self.tracks.get(id))
            .filter(|track| track.is_bookmarkable())
            .cloned()
        else {
            return;
        };
        if self.bookmarks.refused {
            return;
        }
        let library = Arc::clone(&self.library);
        let owner = self.owner;
        let scheduled = self.background.run(
            BOOKMARK_LOOKUP_TASK,
            move || library.bookmarks(),
            move |shell, result, _| shell.finish_bookmark_lookup(owner, &track, result),
        );
        match scheduled {
            Ok(task) => self.bookmarks.lookup = Some(task),
            Err(error) => tracing::warn!(%error, "could not load the bookmarks"),
        }
    }

    fn finish_lookup(
        &mut self,
        track: &Track,
        result: Result<Vec<Bookmark>, SubsonicError>,
    ) -> Change {
        let bookmarks = match result {
            Ok(bookmarks) => bookmarks,
            Err(error) => {
                tracing::debug!(%error, "the server does not keep bookmarks");
                self.bookmarks.refused = true;
                return Change::Silent;
            }
        };
        if self.now.as_ref() != Some(&track.id) {
            return Change::Silent;
        }
        self.bookmarks.offer = bookmarks
            .into_iter()
            .find(|bookmark| bookmark.track == track.id && track.resumes_at(bookmark.position));
        Change::Visible
    }

    pub(super) fn resume_from_bookmark(&mut self) {
        if self.is_waiting_for_requested() {
            return;
        }
        let Some(bookmark) = self.bookmarks.offer.take() else {
            return;
        };
        self.seek_to(bookmark.position);
    }

    fn seek_to(&mut self, target: Duration) {
        self.send(Command::Seek(target));
        self.show_position(target);
    }

    fn write_bookmark(&mut self, change: BookmarkChange) {
        if self.bookmarks.refused {
            return;
        }
        let library = Arc::clone(&self.library);
        self.saves.push(move || {
            if let Err(error) = write(library.as_ref(), &change) {
                tracing::debug!(%error, "could not update the bookmark");
            }
        });
    }
}

fn write(library: &dyn MusicLibrary, change: &BookmarkChange) -> Result<(), SubsonicError> {
    match change {
        BookmarkChange::Save(bookmark) => library.save_bookmark(bookmark),
        BookmarkChange::Delete(track) => library.delete_bookmark(track),
    }
}

impl Shell {
    pub(super) fn finish_bookmark_lookup(
        &mut self,
        owner: PageId,
        track: &Track,
        result: Result<Vec<Bookmark>, SubsonicError>,
    ) -> Change {
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            tracing::debug!("the player bar closed before the bookmarks loaded");
            return Change::Silent;
        };
        player.finish_lookup(track, result)
    }

    pub(super) fn resume_from_bookmark(&mut self) {
        {
            let Some(player) = self.player_mut() else {
                return;
            };
            if player.bookmarks.offer.is_none() || player.is_waiting_for_requested() {
                return;
            }
            player.resume_from_bookmark();
        }
        self.media_changed();
    }
}

pub(super) fn render_resume_offer(player: &Player, palette: &Palette, scale: f32) -> Option<El> {
    if player.is_waiting_for_requested() {
        return None;
    }
    let position = player.bookmarks.offer.as_ref()?.position;
    let label = format!("{RESUME_LABEL} {}", format_duration(position));
    Some(
        row()
            .key(RESUME_ID)
            .shrink_by(0.0)
            .h(RESUME_HEIGHT)
            .px(RESUME_PADDING_X)
            .items_center()
            .radius(RESUME_RADIUS)
            .fill(palette.icon_surface.into())
            .hover_fill(palette.hover_background.into())
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .wheel_passes_below()
            .role("button")
            .label(label.clone())
            .on_press(|shell: &mut Shell, _: &mut Tx| shell.resume_from_bookmark())
            .child(text(label).font(gpui_text_style(RESUME_TEXT_SIZE, NORMAL, scale))),
    )
}
