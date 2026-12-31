use rune::{El, Spring, col, row, text};

use crate::Palette;
use crate::theme::gpui_text_style;

const STATUS_SIZE: f32 = 15.0;
const STATUS_WEIGHT: f32 = 400.0;
const HEADING_SIZE: f32 = 18.0;
const HEADING_WEIGHT: f32 = 600.0;
const HEADING_GAP: f32 = 12.0;

#[must_use]
pub fn status_text(message: impl Into<String>, palette: &Palette, scale: f32) -> El {
    text(message.into())
        .w_full()
        .wrap()
        .font(gpui_text_style(STATUS_SIZE, STATUS_WEIGHT, scale))
        .color(palette.muted_text.into())
        .motion(Spring::NONE)
}

#[must_use]
pub fn page_section(heading: &'static str, body: El, palette: &Palette, scale: f32) -> El {
    page_section_with(heading, None, body, palette, scale)
}

pub(crate) fn page_section_with(
    heading: &'static str,
    action: Option<El>,
    body: El,
    palette: &Palette,
    scale: f32,
) -> El {
    let heading = text(heading)
        .grow(1.0)
        .min_w(0.0)
        .wrap()
        .font(gpui_text_style(HEADING_SIZE, HEADING_WEIGHT, scale))
        .color(palette.text.into());
    col()
        .gap(HEADING_GAP)
        .motion(Spring::NONE)
        .child(
            row()
                .w_full()
                .items_center()
                .gap(HEADING_GAP)
                .child(heading)
                .children(action),
        )
        .child(body)
}

#[cfg(test)]
mod tests {
    use rune::{App, AppSpec, Env};

    use super::*;
    use crate::LIGHT;

    const WINDOW: (f32, f32) = (400.0, 200.0);
    const NARROW: (f32, f32) = (120.0, 200.0);
    const SCALE: f32 = 1.0;
    const MESSAGE: &str = "Nothing starred yet. Use the heart to keep it here.";

    fn rect(size: (f32, f32), key: &str) -> Option<[f32; 4]> {
        let mut runtime = App::new(AppSpec::without_init("section", size, |(), _| {
            page_section(
                "Heading",
                status_text(MESSAGE, &LIGHT, SCALE).key("status"),
                &LIGHT,
                SCALE,
            )
            .key("section")
        }))
        .with_state(())
        .headless_runtime(size, Env::default());
        runtime.frame(0.0);
        runtime.presented(key).map(|(rect, _)| rect)
    }

    #[test]
    fn the_body_starts_below_a_gpui_height_heading() {
        assert_eq!(
            rect(WINDOW, "status").map(|rect| (rect[1], rect[3])),
            Some((41.0, 24.0))
        );
    }

    #[test]
    fn a_long_status_wraps_inside_a_narrow_page() {
        let status = rect(NARROW, "status");
        assert!(
            status.is_some_and(|rect| rect[2] <= NARROW.0 && rect[3] >= 48.0),
            "{status:?}"
        );
    }
}
