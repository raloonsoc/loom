use std::sync::Arc;

use loom_domain::CoverArtId;
use rune::{El, Image, ImageCache, SurfaceFit, icon, row};

use super::Shell;
use crate::{CoverCache, IconName, Palette};

const COVER_RADIUS: f32 = 8.0;
const PLACEHOLDER_SIZE: f32 = 32.0;
const COVER_KEY: &str = "cover-thumbnail";

pub(super) fn thumbnail(
    shell: &Shell,
    id: Option<&CoverArtId>,
    placeholder: IconName,
    size: f32,
    palette: &Palette,
) -> El {
    let frame = row()
        .w(size)
        .h(size)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(COVER_RADIUS)
        .clip_rounded(COVER_RADIUS)
        .fill(palette.icon_surface.into());
    let Some(id) = id else {
        return frame
            .child(icon(placeholder.icon(), PLACEHOLDER_SIZE).color(palette.muted_text.into()));
    };
    let frame = frame.key(format!("{COVER_KEY}-{id}"));
    if let Some(image) = shell
        .browser()
        .and_then(|browser| browser.track_covers.as_ref())
        .and_then(|covers| covers.image(id))
    {
        return frame.pixels_fit(image.pixels(), SurfaceFit::Fill);
    }
    let id = id.clone();
    frame
        .on_mount(move |shell: &mut Shell, _| shell.request_track_cover(&id))
        .child(icon(placeholder.icon(), PLACEHOLDER_SIZE).color(palette.muted_text.into()))
}

pub(super) fn cover_image(image: &Image, size: f32, palette: &Palette) -> El {
    row()
        .size(size, size)
        .shrink_by(0.0)
        .items_center()
        .justify_center()
        .radius(COVER_RADIUS)
        .clip_rounded(COVER_RADIUS)
        .fill(palette.icon_surface.into())
        .pixels_fit(image.pixels(), SurfaceFit::Fill)
}

impl Shell {
    pub(super) fn request_track_cover(&mut self, id: &CoverArtId) {
        let background = self.background.clone();
        let Some(browser) = self.browser_mut() else {
            return;
        };
        let covers = browser.track_covers.get_or_insert_with(|| {
            CoverCache::new(
                Arc::clone(&browser.library),
                Arc::new(ImageCache::new(Arc::new(|| {}))),
                background,
                |shell: &mut Self| shell.browser_mut()?.track_covers.as_mut(),
            )
        });
        covers.cover(id);
    }
}
