use loom_domain::{ArtistCredits, CreditSegment};
use rune::{El, Link, LinkPaint, row, text};

use super::Shell;
use crate::Rgba;
use crate::theme::gpui_text_style;
use crate::visual::truncated_text;

pub(super) fn render(
    credits: &ArtistCredits,
    link_prefix: &str,
    size: f32,
    weight: f32,
    color: Rgba,
    scale: f32,
) -> El {
    let mut artist_index = 0;
    let links = credits.segments().into_iter().map(|segment| match segment {
        CreditSegment::Text(value) => label(value, size, weight, color, scale).shrink_by(0.0),
        CreditSegment::Artist { artist, text } => {
            let index = artist_index;
            artist_index += 1;
            let link_id = format!("{link_prefix}-{index}");
            let label = truncated_text(text)
                .font(gpui_text_style(size, weight, scale))
                .color(color.into())
                .min_w(0.0)
                .key(link_id.clone());
            match artist.id.clone() {
                Some(id) => label
                    .link(
                        Link::new(0..text.len(), link_id)
                            .hover(LinkPaint::new().underline(color.into())),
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
