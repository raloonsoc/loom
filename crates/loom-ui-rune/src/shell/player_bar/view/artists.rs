use loom_domain::{CreditSegment, Track};
use rune::{Cursor, El, Spring, TextDecoration, Tx, row, text};

use super::super::Player;
use super::{ARTIST_LINK_KEY, ARTIST_SIZE, NORMAL};
use crate::Palette;
use crate::shell::Shell;
use crate::theme::gpui_text_style;

pub(super) fn render(track: &Track, player: &Player, palette: &Palette, scale: f32) -> El {
    let style = gpui_text_style(ARTIST_SIZE, NORMAL, scale);
    let mut artist = 0usize;
    let mut links = Vec::new();
    for segment in track.artists.segments() {
        match segment {
            CreditSegment::Text(label) => links.push(
                text(label.to_owned())
                    .shrink_by(0.0)
                    .font(style)
                    .color(palette.muted_text.into()),
            ),
            CreditSegment::Artist {
                text: segment,
                artist: credited,
            } => {
                let hovered = player
                    .hovered_artist
                    .as_ref()
                    .is_some_and(|(id, index)| id == &track.id && *index == artist);
                let label = text(segment.to_owned())
                    .min_w(0.0)
                    .font(style)
                    .color(palette.muted_text.into());
                let key = format!("{ARTIST_LINK_KEY}-{artist}");
                let index = artist;
                artist += 1;
                links.push(match credited.id.clone() {
                    Some(id) => {
                        let label = if hovered {
                            label.text_decoration(TextDecoration::underline(0..segment.len()))
                        } else {
                            label
                        };
                        let track_id = track.id.clone();
                        label
                            .key(key)
                            .truncate()
                            .role("link")
                            .cursor(Cursor::Pointer)
                            .motion(Spring::NONE)
                            .wheel_passes_below()
                            .on_hover_change(move |shell: &mut Shell, hovered, _: &mut Tx| {
                                let Some(player) = shell.player_mut() else {
                                    return;
                                };
                                if hovered {
                                    player.hovered_artist = Some((track_id.clone(), index));
                                } else if player.hovered_artist.as_ref().is_some_and(
                                    |(id, current)| id == &track_id && *current == index,
                                ) {
                                    player.hovered_artist = None;
                                }
                            })
                            .on_press(move |shell: &mut Shell, _: &mut Tx| {
                                shell.open_artist(id.clone());
                            })
                    }
                    None => label.shrink_by(0.0),
                });
            }
        }
    }
    row().w_full().min_w(0.0).clip_x().children(links)
}
