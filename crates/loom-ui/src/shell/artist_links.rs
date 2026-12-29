use loom_domain::{ArtistCredits, CreditSegment};
use rune::{El, Link, LinkPaint, row, text};

use super::Shell;
use crate::Palette;
use crate::Rgba;
use crate::theme::gpui_text_style;
use crate::visual::truncated_text;

pub(super) fn render(
    credits: &ArtistCredits,
    link_prefix: &str,
    size: f32,
    weight: f32,
    color: Rgba,
    palette: &Palette,
    scale: f32,
) -> El {
    let link_color = palette.link(color);
    let mut artist_index = 0;
    let links = credits.segments().into_iter().map(|segment| match segment {
        CreditSegment::Text(value) => label(value, size, weight, color, scale).shrink_by(0.0),
        CreditSegment::Artist { artist, text } => {
            let index = artist_index;
            artist_index += 1;
            let link_id = format!("{link_prefix}-{index}");
            let ink = if artist.id.is_some() {
                link_color
            } else {
                color
            };
            let label = truncated_text(text)
                .font(gpui_text_style(size, weight, scale))
                .color(ink.into())
                .min_w(0.0)
                .key(link_id.clone());
            match artist.id.clone() {
                Some(id) => label
                    .link(
                        Link::new(0..text.len(), link_id)
                            .hover(LinkPaint::new().underline(link_color.into())),
                    )
                    .wheel_passes_below()
                    .focusable(false)
                    .on_link(move |shell: &mut Shell, _, _| {
                        shell.open_artist(id.clone());
                    }),
                None => label,
            }
        }
    });
    row().min_w(0.0).clip_x().children(links)
}

fn label(value: &str, size: f32, weight: f32, color: Rgba, scale: f32) -> El {
    text(value.to_owned())
        .font(gpui_text_style(size, weight, scale))
        .color(color.into())
}
