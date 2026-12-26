use loom_domain::CoverArtId;
use rune::El;

use super::Shell;
use crate::{IconName, Palette, TileShape, render_cover};

const COVER_KEY: &str = "cover-thumbnail";

pub(super) fn thumbnail(
    shell: &Shell,
    id: Option<&CoverArtId>,
    placeholder: IconName,
    size: f32,
    palette: &Palette,
) -> El {
    let image = id.and_then(|id| shell.browser()?.covers.image(id));
    let frame = render_cover(image, placeholder, size, TileShape::Square, palette);
    let Some(id) = id.cloned() else {
        return frame;
    };
    frame
        .key(format!("{COVER_KEY}-{id}"))
        .on_mount(move |shell: &mut Shell, _| {
            if let Some(browser) = shell.browser_mut() {
                browser.covers.cover(&id);
            }
        })
}
