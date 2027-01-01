use std::time::Duration;

use loom_domain::Playlist;
use rune::{El, Tx, col, row, text};

use super::{
    CANCEL_DELETE_ID, CONFIRM_DELETE_ID, LoadedPlaylist, MORE_ID, PLAY_ID, PlaylistPage,
    SHUFFLE_ID, cover, sort,
};
use crate::shell::Shell;
use crate::shell::action_menu::{PlaylistPhoto, PlaylistTarget};
use crate::shell::page_header::{
    self, ACTIONS_GAP, ACTIONS_HEIGHT, SUMMARY_BOTTOM, SUMMARY_SIZE, SUMMARY_WEIGHT,
};
use crate::theme::gpui_text_style;
use crate::visual::{PillKind, pill_button, round_button, text_pill};
use crate::{ActiveTheme, IconName, Palette};

pub(super) const TITLE_ID: &str = "playlist-title";
pub(super) const EMPTY_ID: &str = "playlist-empty";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const MORE_LABEL: &str = "More playlist actions";
const CONFIRM_DELETE_LABEL: &str = "Delete playlist";
const CANCEL_LABEL: &str = "Cancel";
const EMPTY_LABEL: &str = "No songs yet. Add them from the menu of any song or album.";
const SUMMARY_SEPARATOR: &str = " · ";
const SONG_SINGULAR: &str = "song";
const SONG_PLURAL: &str = "songs";
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;

pub(super) const HEADER_LEFT: f32 = 8.0;
const HEADER_BOTTOM: f32 = 24.0;
const COVER_GAP: f32 = 30.0;
const SUMMARY_TOP: f32 = 8.0;
const COMMENT_TOP: f32 = 4.0;
const COMMENT_SIZE: f32 = 14.0;
const COMMENT_LINES: usize = 2;
const EMPTY_SIZE: f32 = 15.0;

pub(super) fn summary(playlist: &Playlist, songs: usize, length: Duration) -> String {
    playlist
        .owner
        .iter()
        .cloned()
        .chain([songs_and_length(songs, length)])
        .collect::<Vec<_>>()
        .join(SUMMARY_SEPARATOR)
}

pub(super) fn songs_and_length(songs: usize, length: Duration) -> String {
    let noun = if songs == 1 {
        SONG_SINGULAR
    } else {
        SONG_PLURAL
    };
    let minutes = length.as_secs().div_ceil(SECONDS_PER_MINUTE);
    let (hours, minutes) = (minutes / MINUTES_PER_HOUR, minutes % MINUTES_PER_HOUR);
    match (hours, minutes) {
        (0, 0) => format!("{songs} {noun}"),
        (0, minutes) => format!("{songs} {noun}{SUMMARY_SEPARATOR}{minutes} min"),
        (hours, 0) => format!("{songs} {noun}{SUMMARY_SEPARATOR}{hours} h"),
        (hours, minutes) => {
            format!("{songs} {noun}{SUMMARY_SEPARATOR}{hours} h {minutes} min")
        }
    }
}

pub(super) fn render(
    shell: &Shell,
    page: &PlaylistPage,
    loaded: &LoadedPlaylist,
    room: f32,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let room = room - HEADER_LEFT - cover::COVER_SIZE - COVER_GAP;
    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .items_start()
        .child(page_header::title_beside(
            TITLE_ID,
            &loaded.playlist.name,
            room,
            palette,
            scale,
        ))
        .child(
            line(&loaded.summary, SUMMARY_SIZE, palette, scale)
                .wrap()
                .mt(SUMMARY_TOP),
        )
        .children(loaded.playlist.comment.as_ref().map(|comment| {
            line(comment, COMMENT_SIZE, palette, scale)
                .wrap()
                .max_lines(COMMENT_LINES)
                .help_when_truncated(comment)
                .mt(COMMENT_TOP)
        }))
        .child(actions(shell, page, loaded, theme, scale).mt(SUMMARY_BOTTOM));
    row()
        .w_full()
        .items_end()
        .gap(COVER_GAP)
        .pl(HEADER_LEFT)
        .pb(HEADER_BOTTOM)
        .child(cover::cover_art(shell, page, loaded, theme, scale))
        .child(words)
}

pub(super) fn nothing_here(palette: &Palette, scale: f32) -> El {
    line(EMPTY_LABEL, EMPTY_SIZE, palette, scale)
        .key(EMPTY_ID)
        .wrap()
        .pl(HEADER_LEFT)
}

fn line(words: &str, size: f32, palette: &Palette, scale: f32) -> El {
    text(words.to_owned())
        .max_w_full()
        .font(gpui_text_style(size, SUMMARY_WEIGHT, scale))
        .color(palette.muted_text.into())
}

fn actions(
    shell: &Shell,
    page: &PlaylistPage,
    loaded: &LoadedPlaylist,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let playable = !page.tracks.is_empty();
    let actions = row()
        .max_w_full()
        .flex_wrap()
        .items_center()
        .gap(ACTIONS_GAP);
    let actions = if playable {
        actions
            .child(
                pill_button(
                    PLAY_ID,
                    IconName::Play,
                    PLAY_LABEL,
                    PillKind::Primary,
                    theme,
                    scale,
                )
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.play_open_playlist()),
            )
            .child(
                pill_button(
                    SHUFFLE_ID,
                    IconName::Shuffle,
                    SHUFFLE_LABEL,
                    PillKind::Quiet,
                    theme,
                    scale,
                )
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.shuffle_open_playlist()),
            )
            .child(sort::button(page.tracks.order(), theme, scale))
    } else {
        actions
    };
    if page.confirming_delete {
        return actions
            .child(
                pill_button(
                    CONFIRM_DELETE_ID,
                    IconName::Delete,
                    CONFIRM_DELETE_LABEL,
                    PillKind::Danger,
                    theme,
                    scale,
                )
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.confirm_delete_open_playlist()),
            )
            .child(
                text_pill(
                    CANCEL_DELETE_ID,
                    CANCEL_LABEL,
                    PillKind::Quiet,
                    theme,
                    scale,
                )
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.set_confirming_delete(false)),
            );
    }
    actions.child(more_button(shell, loaded, theme))
}

fn more_button(shell: &Shell, loaded: &LoadedPlaylist, theme: &ActiveTheme) -> El {
    let playlist = loaded.playlist.clone();
    let photo = match &shell.custom_covers {
        None => PlaylistPhoto::Unsupported,
        Some(covers) if covers.has_custom(&playlist.id) => PlaylistPhoto::Chosen,
        Some(_) => PlaylistPhoto::Automatic,
    };
    let target = PlaylistTarget { playlist, photo };
    round_button(
        MORE_ID,
        ACTIONS_HEIGHT,
        IconName::More,
        theme.palette.text,
        MORE_LABEL,
        theme,
    )
    .on_press(move |shell: &mut Shell, tx: &mut Tx| {
        let at = tx
            .press_point()
            .map_or((0.0, 0.0), |point| (point.window_x, point.window_y));
        shell.open_playlist_menu(target.clone(), at, tx);
    })
}
