use std::sync::Arc;
use std::time::Duration;

use loom_domain::{CreditSegment, Track, TrackId};
use rune::{Cursor, El, Link, LinkPaint, Spring, Tx, col, el, icon, row, text};

use super::{Edit, ROW_HEIGHT, RowEditing, menu_target};
use crate::shell::Shell;
use crate::shell::cover_thumb::thumbnail;
use crate::theme::gpui_text_style;
use crate::visual::playing_bars;
use crate::{IconName, Palette};

const PADDING_X: f32 = 16.0;
pub(super) const ROW_RADIUS: f32 = 8.0;
const NUMBER_WIDTH: f32 = 32.0;
const GAP: f32 = 16.0;
pub(super) const ROW_TEXT_SIZE: f32 = 14.0;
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
    pub(super) playlist_edit: Option<Edit>,
    pub(super) covers: bool,
    pub(super) playing: Option<(TrackId, [f32; 3])>,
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
            Some((_, heights)) => playing_bars("playing-mark", &self.palette, *heights),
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
        if shell.track_drop_hover == Some((self.id, index)) {
            line = line.fill(self.palette.selected_background.into());
        } else if playing.is_some() {
            line = line.fill(self.palette.positive_surface.into());
        } else {
            line = line.hover_fill(self.palette.hover_background.into());
        }
        let target = Arc::new(menu_target(track, &self.editing, index));
        line = self
            .row_interactions(line, index, Arc::clone(&target))
            .child(
                row()
                    .w(NUMBER_WIDTH)
                    .shrink_by(0.0)
                    .items_center()
                    .child(number),
            )
            .child(self.title(shell, track, playing.is_some()))
            .child(self.album(track))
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

    fn row_interactions(&self, line: El, index: usize, target: Arc<super::MenuTarget>) -> El {
        let tracks = Arc::clone(&self.tracks);
        line.on_press(move |shell: &mut Shell, _: &mut Tx| {
            shell.play_tracks(tracks.to_vec(), index);
        })
        .focusable(false)
        .on_secondary_press(move |shell: &mut Shell, point, tx| {
            shell.open_action_menu(target.as_ref().clone(), (point.x, point.y), tx);
        })
    }

    fn more_button(&self, target: Arc<super::MenuTarget>) -> El {
        row()
            .key("track-more")
            .size(CONTROL_SIZE, CONTROL_SIZE)
            .shrink_by(0.0)
            .center()
            .radius(CONTROL_RADIUS)
            .group_opacity(0.0, 1.0)
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .hover_fill(self.palette.hover_background.into())
            .on_press(move |shell: &mut Shell, tx: &mut Tx| {
                let at = tx
                    .press_point()
                    .map_or((0.0, 0.0), |point| (point.window_x, point.window_y));
                shell.open_action_menu(target.as_ref().clone(), at, tx);
            })
            .focusable(false)
            .role("button")
            .label("More track actions")
            .child(icon(IconName::More.icon(), CONTROL_ICON).color(self.palette.muted_text.into()))
    }

    fn label(&self, content: impl Into<String>, size: f32) -> El {
        text(content.into()).font(gpui_text_style(size, REGULAR, self.scale))
    }

    fn title(&self, shell: &Shell, track: &Track, playing: bool) -> El {
        let mut title = self.label(track.title.clone(), ROW_TEXT_SIZE).truncate();
        if playing {
            title = title.color(self.palette.playing_accent.into());
        }
        let mut lines = col().grow(1.0).min_w(0.0).gap(LINE_GAP).child(title);
        if track.artists.display.is_some() {
            lines = lines.child(
                row().min_w(0.0).clip_x().children(
                    track
                        .artists
                        .segments()
                        .into_iter()
                        .enumerate()
                        .map(|(index, segment)| match segment {
                            CreditSegment::Text(value) => self
                                .label(value, DETAIL_SIZE)
                                .shrink_by(0.0)
                                .color(self.palette.muted_text.into()),
                            CreditSegment::Artist { artist, text } => {
                                let label = self
                                    .label(text, DETAIL_SIZE)
                                    .min_w(0.0)
                                    .truncate()
                                    .color(self.palette.muted_text.into())
                                    .key(format!("track-artist-{index}"));
                                match artist.id.clone() {
                                    Some(id) => label
                                        .link(
                                            Link::new(0..text.len(), "artist").hover(
                                                LinkPaint::new()
                                                    .underline(self.palette.muted_text.into()),
                                            ),
                                        )
                                        .focusable(false)
                                        .on_link(move |shell: &mut Shell, _, _| {
                                            shell.open_artist(id.clone());
                                        }),
                                    None => label,
                                }
                            }
                        }),
                ),
            );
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
        row().w_frac(ALBUM_FRACTION).min_w(0.0).child(
            self.label(track.album.as_deref().unwrap_or_default(), ROW_TEXT_SIZE)
                .w_full()
                .min_w(0.0)
                .truncate()
                .color(self.palette.muted_text.into()),
        )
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
