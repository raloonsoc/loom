use gpui_kit as gpui;
use gpui_kit::TestAppContext;

use super::{CoverColors, FIRST_FRAME, extract_colors, image_from_bytes};

#[path = "../../../tests/fixtures/cover_colors.rs"]
mod fixtures;

#[gpui::test]
fn gpui_cover_colors_match_the_shared_fixtures(cx: &mut TestAppContext) {
    let renderer = cx.update(|app| app.svg_renderer());
    for fixture in fixtures::COVERS {
        let image = image_from_bytes(fixture.bytes.to_vec());
        let size = image
            .as_ref()
            .and_then(|image| image.to_image_data(renderer.clone()).ok())
            .map(|image| image.size(FIRST_FRAME))
            .map(|size| [u32::from(size.width), u32::from(size.height)]);
        assert_eq!(size, Some(fixture.size), "{}", fixture.name);

        let colors = image.and_then(|image| extract_colors(&image, renderer.clone()));
        let channels: Vec<_> = colors
            .iter()
            .flat_map(CoverColors::iter)
            .map(|rgba| [rgba.r, rgba.g, rgba.b])
            .collect();
        fixture.check(&channels);
    }
}
