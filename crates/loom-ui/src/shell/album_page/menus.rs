use loom_domain::{Album, Track};
use rune::{Cursor, El, Spring, Tx, icon, row};

use super::tracks::track_more_id;
use crate::shell::{MenuTarget, Shell};
use crate::visual::{hoverable, round_button};
use crate::{ActiveTheme, IconName, Palette};

pub(in crate::shell) const ALBUM_MORE_ID: &str = "album-more";
pub(in crate::shell) const MORE_TRACK_LABEL: &str = "More track actions";
const MORE_ALBUM_LABEL: &str = "More album actions";
pub(super) const MORE_SIZE: f32 = 28.0;
const MORE_ICON_SIZE: f32 = 16.0;
const MORE_RADIUS: f32 = 6.0;
const HIDDEN: f32 = 0.0;
const SHOWN: f32 = 1.0;

pub(super) fn with_track_menu(
    element: El,
    position: usize,
    track: &Track,
    palette: &Palette,
) -> El {
    let target = MenuTarget::Track {
        track: Box::new(track.clone()),
        entry: None,
    };
    let right_target = target.clone();
    element
        .child(
            hoverable(row(), palette)
                .key(track_more_id(position))
                .size(MORE_SIZE, MORE_SIZE)
                .shrink_by(0.0)
                .center()
                .radius(MORE_RADIUS)
                .group_opacity(HIDDEN, SHOWN)
                .motion(Spring::NONE)
                .cursor(Cursor::Pointer)
                .on_press(move |shell: &mut Shell, tx: &mut Tx| {
                    let at = tx
                        .press_point()
                        .map_or((0.0, 0.0), |point| (point.window_x, point.window_y));
                    shell.open_action_menu(target.clone(), at, tx);
                })
                .focusable(false)
                .role("button")
                .label(MORE_TRACK_LABEL)
                .help(MORE_TRACK_LABEL)
                .child(
                    icon(IconName::More.icon(), MORE_ICON_SIZE).color(palette.muted_text.into()),
                ),
        )
        .on_secondary_press(move |shell: &mut Shell, point, tx: &mut Tx| {
            shell.open_action_menu(right_target.clone(), (point.x, point.y), tx);
        })
}

pub(super) fn album_more_button(album: &Album, side: f32, theme: &ActiveTheme) -> El {
    let target = MenuTarget::Album(Box::new(album.clone()));
    round_button(
        ALBUM_MORE_ID,
        side,
        IconName::More,
        theme.palette.text,
        MORE_ALBUM_LABEL,
        theme,
    )
    .on_press(move |shell: &mut Shell, tx: &mut Tx| {
        let at = tx
            .press_point()
            .map_or((0.0, 0.0), |point| (point.window_x, point.window_y));
        shell.open_action_menu(target.clone(), at, tx);
    })
}
