use rune::{Cx, El, Titlebar, row};

use super::{Screen, Shell};
use crate::Palette;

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

pub(super) fn render(screen: &Screen, palette: &Palette, cx: &Cx<Shell>) -> El {
    let bar = row()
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
        );
    match screen {
        Screen::Connect(_) => bar.fill(palette.page_background.into()),
        Screen::Library { .. } => bar,
    }
}

#[cfg(test)]
mod tests {
    use rune::Env;

    use super::{TITLE_BAR_HEIGHT, TITLE_BAR_KEY};
    use crate::shell::test_support::{runtime, runtime_in, startup};

    #[test]
    fn title_bar_is_presented_at_the_top_of_the_window() {
        let mut runtime = runtime();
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
            let mut runtime = runtime_in(startup(), Env::new(dark, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            let filled: Vec<_> = elements
                .iter()
                .filter(|element| {
                    element.fill.a > 0.0
                        && element.rect[1] < TITLE_BAR_HEIGHT
                        && element.rect[1] + element.rect[3] > 0.0
                })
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

    #[test]
    fn translucent_windows_keep_the_theme_tint_over_the_material() {
        use loom_domain::{AccentColor, WindowMaterial};

        use crate::window_material::WINDOW_TINT_KEY;
        use crate::{ActiveTheme, Appearance};

        for material in [WindowMaterial::Blurred, WindowMaterial::Glass] {
            let mut startup = startup();
            startup.settings.window_material = material;
            let theme = ActiveTheme::new(Appearance::Dark, material, AccentColor::Theme);
            let tint = theme.palette.page_background.into();
            let mut runtime = runtime_in(startup, Env::new(true, 1.0));
            runtime.frame(0.0);
            let elements = runtime.elements();
            for key in [WINDOW_TINT_KEY, TITLE_BAR_KEY] {
                assert!(
                    elements
                        .iter()
                        .any(|element| element.key.as_deref() == Some(key) && element.fill == tint),
                    "{material:?}: {key}"
                );
            }
        }
    }
}
