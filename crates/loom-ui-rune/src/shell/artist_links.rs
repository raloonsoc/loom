use loom_domain::{ArtistCredits, CreditSegment};
use rune::{El, Link, LinkPaint, row, text};

use super::Shell;
use crate::Palette;
use crate::theme::gpui_text_style;

const TEXT_WEIGHT: f32 = 400.0;

pub(super) fn render(
    credits: &ArtistCredits,
    link_prefix: &str,
    size: f32,
    palette: &Palette,
    scale: f32,
) -> El {
    let mut artist_index = 0;
    let links = credits.segments().into_iter().map(|segment| match segment {
        CreditSegment::Text(value) => label(value, size, palette, scale).shrink_by(0.0),
        CreditSegment::Artist { artist, text } => {
            let index = artist_index;
            artist_index += 1;
            let link_id = format!("{link_prefix}-{index}");
            let label = label(text, size, palette, scale)
                .min_w(0.0)
                .truncate()
                .key(link_id.clone());
            match artist.id.clone() {
                Some(id) => label
                    .link(
                        Link::new(0..text.len(), link_id)
                            .hover(LinkPaint::new().underline(palette.muted_text.into())),
                    )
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

fn label(value: &str, size: f32, palette: &Palette, scale: f32) -> El {
    text(value.to_owned())
        .font(gpui_text_style(size, TEXT_WEIGHT, scale))
        .color(palette.muted_text.into())
}
