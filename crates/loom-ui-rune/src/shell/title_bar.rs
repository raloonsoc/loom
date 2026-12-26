use rune::{Cx, El, Titlebar, row};

use super::Shell;

mod window_frame;

const TITLE_BAR_KEY: &str = "title-bar";
const TITLE_BAR_HEIGHT: f32 = 52.0;
const TRAFFIC_LIGHT_X: f32 = 16.0;
const TRAFFIC_LIGHT_Y: f32 = 20.0;
const CONTROLS_PADDING_RIGHT: f32 = 16.0;

pub(super) const fn titlebar() -> Titlebar {
    Titlebar::new(TITLE_BAR_HEIGHT)
        .traffic_lights(TRAFFIC_LIGHT_X, TRAFFIC_LIGHT_Y)
        .controls(window_frame::CONTROLS)
        .own_frame(window_frame::OWN_FRAME)
}

pub(super) fn render(cx: &Cx<Shell>) -> El {
    row()
        .key(TITLE_BAR_KEY)
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .items_center()
        .child(
            row()
                .grow(1.0)
                .h_full()
                .pl(window_frame::LEADING_INSET)
                .window_drag(),
        )
        .child(
            row()
                .h_full()
                .items_center()
                .pr(CONTROLS_PADDING_RIGHT)
                .child(window_frame::window_controls(cx)),
        )
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::Env;

    use super::TITLE_BAR_KEY;
    use crate::app;
    use crate::shell::INITIAL_SIZE;

    #[test]
    fn title_bar_is_presented_at_the_top_of_the_window() {
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(
            runtime.presented(TITLE_BAR_KEY).map(|(rect, _)| rect),
            Some([0.0, 0.0, 1280.0, 52.0]),
        );
    }

    #[test]
    fn the_opaque_title_bar_shows_the_page_background_like_gpui() {
        use crate::theme::{DARK, LIGHT};

        for (dark, palette) in [(false, LIGHT), (true, DARK)] {
            let mut runtime = app(WindowMaterial::Opaque, None)
                .headless_runtime(INITIAL_SIZE, Env::new(dark, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            let filled: Vec<_> = elements
                .iter()
                .filter(|element| element.fill.a > 0.0)
                .map(|element| element.fill)
                .collect();
            assert_eq!(
                filled.first().copied(),
                Some(palette.page_background.into())
            );
            assert!(
                !filled.contains(&palette.surface.into()),
                "nothing covers the page background"
            );
        }
    }
}
