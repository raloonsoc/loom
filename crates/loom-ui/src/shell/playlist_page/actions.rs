use rune::{El, Tx, col, row, text};

use super::cover;
use super::{
    CANCEL_DELETE_ID, CONFIRM_DELETE_ID, DELETE_ID, LoadedPlaylist, PLAY_ID, PlaylistPage,
    SHUFFLE_ID,
};
use crate::ActiveTheme;
use crate::IconName;
use crate::shell::Shell;
use crate::shell::playlist_button::{Look, Variant, button};
use crate::theme::gpui_text_style;

const EYEBROW: &str = "PLAYLIST";
const PLAY_LABEL: &str = "Play";
const SHUFFLE_LABEL: &str = "Shuffle";
const DELETE_LABEL: &str = "Delete";
const CONFIRM_DELETE_LABEL: &str = "Delete playlist";
const CANCEL_LABEL: &str = "Cancel";

const HEADER_GAP: f32 = 28.0;
const HEADER_BOTTOM: f32 = 24.0;
const EYEBROW_SIZE: f32 = 11.0;
const TITLE_SIZE: f32 = 40.0;
const TITLE_WEIGHT: f32 = 700.0;
const SUMMARY_SIZE: f32 = 15.0;
const COMMENT_SIZE: f32 = 14.0;
const TEXT_WEIGHT: f32 = 400.0;
const INFO_GAP: f32 = 6.0;
const ACTIONS_TOP: f32 = 12.0;
const ACTIONS_GAP: f32 = 8.0;

pub(super) fn header(
    shell: &Shell,
    page: &PlaylistPage,
    loaded: &LoadedPlaylist,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let mut info = col()
        .grow(1.0)
        .min_w(0.0)
        .gap(INFO_GAP)
        .child(
            text(EYEBROW)
                .font(gpui_text_style(EYEBROW_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        )
        .child(
            text(loaded.playlist.name.clone())
                .truncate()
                .font(gpui_text_style(TITLE_SIZE, TITLE_WEIGHT, scale)),
        )
        .child(
            text(loaded.summary.clone())
                .w_full()
                .wrap()
                .font(gpui_text_style(SUMMARY_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        );
    if let Some(comment) = loaded.playlist.comment.clone() {
        info = info.child(
            text(comment)
                .w_full()
                .wrap()
                .font(gpui_text_style(COMMENT_SIZE, TEXT_WEIGHT, scale))
                .color(palette.muted_text.into()),
        );
    }
    info = info.child(actions(shell, page, theme, scale));
    row()
        .items_end()
        .gap(HEADER_GAP)
        .pb(HEADER_BOTTOM)
        .child(cover::cover_art(shell, page, loaded, theme, scale))
        .child(info)
}

fn actions(shell: &Shell, page: &PlaylistPage, theme: &ActiveTheme, scale: f32) -> El {
    let mut actions = row()
        .pt(ACTIONS_TOP)
        .items_center()
        .gap(ACTIONS_GAP)
        .child(button(
            Look {
                key: PLAY_ID,
                label: Some(PLAY_LABEL),
                icon: Some(IconName::Play),
                variant: Variant::Primary,
                small: false,
            },
            theme,
            scale,
            |shell: &mut Shell, _: &mut Tx| shell.play_open_playlist(),
        ))
        .child(button(
            Look {
                key: SHUFFLE_ID,
                label: Some(SHUFFLE_LABEL),
                icon: Some(IconName::Shuffle),
                variant: Variant::Outline,
                small: false,
            },
            theme,
            scale,
            |shell: &mut Shell, _: &mut Tx| shell.shuffle_open_playlist(),
        ));
    if page.confirming_delete {
        actions = actions
            .child(button(
                Look {
                    key: CONFIRM_DELETE_ID,
                    label: Some(CONFIRM_DELETE_LABEL),
                    icon: None,
                    variant: Variant::Danger,
                    small: false,
                },
                theme,
                scale,
                |shell: &mut Shell, _: &mut Tx| shell.confirm_delete_open_playlist(),
            ))
            .child(button(
                Look {
                    key: CANCEL_DELETE_ID,
                    label: Some(CANCEL_LABEL),
                    icon: None,
                    variant: Variant::Ghost,
                    small: false,
                },
                theme,
                scale,
                |shell: &mut Shell, _: &mut Tx| shell.set_confirming_delete(false),
            ));
    } else {
        actions = actions.child(button(
            Look {
                key: DELETE_ID,
                label: Some(DELETE_LABEL),
                icon: Some(IconName::Delete),
                variant: Variant::Outline,
                small: false,
            },
            theme,
            scale,
            |shell: &mut Shell, _: &mut Tx| shell.set_confirming_delete(true),
        ));
    }
    if let Some(remove) = cover::remove_photo_button(shell, page, theme, scale) {
        actions = actions.child(remove);
    }
    actions
}
