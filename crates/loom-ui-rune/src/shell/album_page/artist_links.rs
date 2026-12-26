use loom_domain::{ArtistCredits, CreditSegment, CreditedArtist};
use rune::{El, Link, LinkPaint, Spring, TextStyle, Tx, row, text};

use super::super::Shell;
use crate::theme::gpui_text_style;

pub(super) fn artist_link_id(link_id: &'static str, artist: usize) -> String {
    format!("{link_id}-{artist}")
}

pub(super) fn render_artist_links(
    link_id: &'static str,
    credits: &ArtistCredits,
    size: f32,
    weight: f32,
    color: crate::Rgba,
    scale: f32,
) -> El {
    let style = gpui_text_style(size, weight, scale);
    let mut artist = 0;
    let mut links: Vec<El> = Vec::new();
    for segment in credits.segments() {
        match segment {
            CreditSegment::Text(value) => links.push(
                text(value.to_owned())
                    .font(style)
                    .color(color.into())
                    .truncate()
                    .shrink_by(0.0),
            ),
            CreditSegment::Artist {
                artist: credited,
                text: text_value,
            } => {
                links.push(render_link(
                    artist_link_id(link_id, artist),
                    credited,
                    text_value,
                    style,
                    color,
                ));
                artist += 1;
            }
        }
    }
    row()
        .min_w(0.0)
        .items_center()
        .clip_x()
        .motion(Spring::NONE)
        .children(links)
}

fn render_link(
    key: String,
    artist: &CreditedArtist,
    value: &str,
    style: TextStyle,
    color: crate::Rgba,
) -> El {
    let label = text(value.to_owned())
        .key(key.clone())
        .min_w(0.0)
        .truncate()
        .motion(Spring::NONE)
        .font(style)
        .color(color.into());
    let Some(id) = artist.id.clone() else {
        return label;
    };
    label
        .link(Link::new(0..value.len(), key).hover(LinkPaint::new().underline(color.into())))
        .on_link(move |shell: &mut Shell, _, _: &mut Tx| {
            shell.open_artist(id.clone());
        })
}
