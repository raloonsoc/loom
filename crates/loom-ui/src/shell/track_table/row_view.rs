use std::sync::Arc;
use std::time::Duration;

use loom_domain::{PlaylistSort, Track, TrackId};
use rune::{Cursor, El, Spring, Tx, col, el, icon, row, text};

use super::{Edit, ROW_HEIGHT, RowEditing, RowWidth, TrackListing};
use crate::shell::album_page::MORE_TRACK_LABEL;
use crate::shell::artist_links;
use crate::shell::cover_thumb::thumbnail;
use crate::shell::{MenuTarget, PlaylistEntry, Shell};
use crate::theme::gpui_text_style;
use crate::visual::hoverable;
use crate::visual::outline_selected;
use crate::visual::truncated_text;
use crate::visual::{MarkMotion, playing_bars};
use crate::{IconName, Palette};

const PADDING_X: f32 = 16.0;
pub(super) const ROW_RADIUS: f32 = 12.0;
const NUMBER_WIDTH: f32 = 32.0;
const GAP: f32 = 16.0;
pub(super) const ROW_TEXT_SIZE: f32 = 14.0;
const TITLE_TEXT_SIZE: f32 = 15.0;
const TITLE_WEIGHT: f32 = 500.0;
const PLAYING_TITLE_WEIGHT: f32 = 600.0;
const ALBUM_FRACTION: f32 = 0.3;
const CONTROL_SIZE: f32 = 28.0;
const CONTROL_ICON: f32 = 16.0;
const CONTROL_RADIUS: f32 = 6.0;
const COVER_SIZE: f32 = 40.0;
const TITLE_GAP: f32 = 12.0;
const LINE_GAP: f32 = 2.0;
const DETAIL_SIZE: f32 = 13.0;
pub(super) const REGULAR: f32 = 400.0;
const SECONDS_PER_MINUTE: u64 = 60;
const TABULAR: [([u8; 4], u16); 1] = [(*b"tnum", 1)];

pub(super) struct Rows {
    pub(super) id: &'static str,
    pub(super) tracks: Arc<[Track]>,
    pub(super) editing: RowEditing,
    pub(super) order: PlaylistSort,
    pub(super) playlist_edit: Option<Edit>,
    pub(super) covers: bool,
    pub(super) width: RowWidth,
    pub(super) playing: Option<(TrackId, MarkMotion)>,
    pub(super) palette: Palette,
    pub(super) scale: f32,
}

impl Rows {
    pub(super) fn render(&self, shell: &Shell, index: usize) -> El {
        let Some(track) = self.tracks.get(index) else {
            return el();
        };
        let playing = self.playing.as_ref().filter(|(id, _)| id == &track.id);
        let number = match playing {
            Some((_, motion)) => playing_bars("playing-mark", self.palette.playing_accent, *motion),
            None => self
                .label((index + 1).to_string(), ROW_TEXT_SIZE)
                .font_features(TABULAR)
                .color(self.palette.muted_text.into()),
        };
        let mut line = row()
            .w_full()
            .h(ROW_HEIGHT)
            .shrink_by(0.0)
            .px(PADDING_X)
            .items_center()
            .gap(GAP)
            .radius(ROW_RADIUS)
            .motion(Spring::NONE)
            .hover_group()
            .cursor(Cursor::Pointer);
        if shell.row_drop_hover == Some((self.id, index)) {
            line = outline_selected(
                line.fill(self.palette.selected_background.into()),
                &self.palette,
            );
        } else if playing.is_some() {
            line = outline_selected(
                line.fill(self.palette.positive_surface.into()),
                &self.palette,
            );
        } else {
            line = hoverable(line, &self.palette);
        }
        let target = Arc::new(self.menu_target(track, index));
        line = self
            .row_interactions(line, index, Arc::clone(&target))
            .child(
                row()
                    .w(NUMBER_WIDTH)
                    .shrink_by(0.0)
                    .items_center()
                    .child(number),
            )
            .child(self.title(shell, track, index, playing.is_some()))
            .children((self.width == RowWidth::Wide).then(|| self.album(track)))
            .child(
                self.label(
                    track.duration.map_or_else(String::new, clock),
                    ROW_TEXT_SIZE,
                )
                .font_features(TABULAR)
                .shrink_by(0.0)
                .color(self.palette.muted_text.into()),
            );
        line = line.child(self.more_button(target));
        let line = match self.playlist_edit {
            Some(edit) => self.draggable(line, index, track, edit),
            None => line,
        };
        row()
            .w_full()
            .child(line.key(format!("{}-{index}", self.id)))
    }

    fn menu_target(&self, track: &Track, index: usize) -> MenuTarget {
        let entry = match &self.editing {
            RowEditing::Locked => None,
            RowEditing::Playlist(playlist) => {
                self.order
                    .position(index, self.tracks.len())
                    .map(|index| PlaylistEntry {
                        playlist: playlist.clone(),
                        index,
                        listing: TrackListing {
                            tracks: Arc::clone(&self.tracks),
                            order: self.order,
                        },
                    })
            }
        };
        MenuTarget::Track {
            track: Box::new(track.clone()),
            entry,
        }
    }

    fn row_interactions(&self, line: El, index: usize, target: Arc<MenuTarget>) -> El {
        let tracks = Arc::clone(&self.tracks);
        line.on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.play_tracks(tracks.to_vec(), index);
        })
        .focusable(false)
        .on_secondary_press(move |shell: &mut Shell, point, tx| {
            shell.open_action_menu(target.as_ref().clone(), (point.x, point.y), tx);
        })
    }

    fn more_button(&self, target: Arc<MenuTarget>) -> El {
        hoverable(row(), &self.palette)
            .key("track-more")
            .size(CONTROL_SIZE, CONTROL_SIZE)
            .shrink_by(0.0)
            .center()
            .radius(CONTROL_RADIUS)
            .group_opacity(0.0, 1.0)
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .on_press(move |shell: &mut Shell, tx: &mut Tx| {
                let at = tx
                    .press_point()
                    .map_or((0.0, 0.0), |point| (point.window_x, point.window_y));
                shell.open_action_menu(target.as_ref().clone(), at, tx);
            })
            .focusable(false)
            .role("button")
            .label(MORE_TRACK_LABEL)
            .help(MORE_TRACK_LABEL)
            .child(icon(IconName::More.icon(), CONTROL_ICON).color(self.palette.muted_text.into()))
    }

    fn label(&self, content: impl Into<String>, size: f32) -> El {
        text(content.into()).font(gpui_text_style(size, REGULAR, self.scale))
    }

    fn title(&self, shell: &Shell, track: &Track, index: usize, playing: bool) -> El {
        let (weight, ink) = if playing {
            (PLAYING_TITLE_WEIGHT, self.palette.playing_accent)
        } else {
            (TITLE_WEIGHT, self.palette.text)
        };
        let title = truncated_text(&track.title)
            .font(gpui_text_style(TITLE_TEXT_SIZE, weight, self.scale))
            .color(ink.into());
        let mut lines = col().grow(1.0).min_w(0.0).gap(LINE_GAP).child(title);
        if self.width == RowWidth::Narrow {
            lines = lines.child(self.album_name(track, DETAIL_SIZE));
        } else if track.artists.display.is_some() {
            let link_prefix = format!("{}-artist-{index}", self.id);
            lines = lines.child(artist_links::render(
                &track.artists,
                &link_prefix,
                DETAIL_SIZE,
                REGULAR,
                self.palette.muted_text,
                &self.palette,
                self.scale,
            ));
        }
        let mut cell = row().grow(1.0).min_w(0.0).items_center().gap(TITLE_GAP);
        if self.covers {
            cell = cell.child(thumbnail(
                shell,
                track.cover_art.as_ref(),
                IconName::MusicNote,
                COVER_SIZE,
                &self.palette,
            ));
        }
        cell.child(lines)
    }

    fn album(&self, track: &Track) -> El {
        row()
            .w_frac(ALBUM_FRACTION)
            .min_w(0.0)
            .child(self.album_name(track, ROW_TEXT_SIZE))
    }

    fn album_name(&self, track: &Track, size: f32) -> El {
        truncated_text(track.album.as_deref().unwrap_or_default())
            .font(gpui_text_style(size, REGULAR, self.scale))
            .w_full()
            .min_w(0.0)
            .color(self.palette.muted_text.into())
    }
}

fn clock(duration: Duration) -> String {
    let seconds = duration.as_secs();
    format!(
        "{}:{:02}",
        seconds / SECONDS_PER_MINUTE,
        seconds % SECONDS_PER_MINUTE
    )
}
