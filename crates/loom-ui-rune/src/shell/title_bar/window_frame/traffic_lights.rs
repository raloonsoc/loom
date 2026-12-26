use rune::{CloseResponse, Color, Cx, El, TextStyle, Tx, el, row, text};

use crate::shell::Shell;

const LIGHT_SIZE: f32 = 12.0;
const LIGHT_RADIUS: f32 = LIGHT_SIZE / 2.0;
const LIGHT_GAP: f32 = 8.0;
const LIGHT_BORDER: f32 = 1.0;
const GLYPH_SIZE: f32 = 10.0;
const GLYPH_WEIGHT: f32 = 400.0;
const GLYPH_STYLE: TextStyle = TextStyle::new(GLYPH_SIZE, GLYPH_WEIGHT).lh(LIGHT_SIZE);
const GLYPH_HIDDEN: f32 = 0.0;
const GLYPH_VISIBLE: f32 = 1.0;
const CLOSE_COLOR: u32 = 0x00ff_5f57;
const MINIMIZE_COLOR: u32 = 0x00fe_bc2e;
const MAXIMIZE_COLOR: u32 = 0x0028_c840;
const INACTIVE_COLOR: u32 = 0x9999_9966;
const BORDER_COLOR: u32 = 0x0000_001f;
const GLYPH_COLOR: u32 = 0x0000_0099;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WindowButton {
    Minimize,
    Maximize,
    Close,
}

impl WindowButton {
    const ALL: [Self; 3] = [Self::Minimize, Self::Maximize, Self::Close];

    const fn id(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
            Self::Close => "window-close",
        }
    }

    const fn glyph(self) -> &'static str {
        match self {
            Self::Minimize => "−",
            Self::Maximize => "+",
            Self::Close => "×",
        }
    }

    fn color(self) -> Color {
        Color::srgb(match self {
            Self::Minimize => MINIMIZE_COLOR,
            Self::Maximize => MAXIMIZE_COLOR,
            Self::Close => CLOSE_COLOR,
        })
    }
}

pub(super) fn render(cx: &Cx<Shell>) -> El {
    let active = cx.window_focused();
    row()
        .hover_group()
        .items_center()
        .gap(LIGHT_GAP)
        .children(WindowButton::ALL.map(|button| light(button, active)))
}

fn light(button: WindowButton, active: bool) -> El {
    el().key(button.id())
        .size(LIGHT_SIZE, LIGHT_SIZE)
        .radius(LIGHT_RADIUS)
        .border(LIGHT_BORDER, Color::srgba(BORDER_COLOR))
        .fill(if active {
            button.color()
        } else {
            Color::srgba(INACTIVE_COLOR)
        })
        .center()
        .child(
            text(button.glyph())
                .font(GLYPH_STYLE)
                .color(Color::srgba(GLYPH_COLOR))
                .group_opacity(GLYPH_HIDDEN, GLYPH_VISIBLE),
        )
        .on_press(move |shell: &mut Shell, tx: &mut Tx| match button {
            WindowButton::Minimize => tx.minimize(),
            WindowButton::Maximize => tx.toggle_maximized(),
            WindowButton::Close => match shell.close_requested() {
                CloseResponse::Close => tx.close_window(),
                CloseResponse::Defer => {}
            },
        })
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::Env;

    use super::{LIGHT_SIZE, WindowButton};
    use crate::app;
    use crate::shell::INITIAL_SIZE;

    #[test]
    fn traffic_lights_keep_their_order_and_ids() {
        assert_eq!(
            WindowButton::ALL.map(WindowButton::id),
            ["window-minimize", "window-maximize", "window-close"],
        );
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        let mut previous = f32::NEG_INFINITY;
        for button in WindowButton::ALL {
            let presented = runtime.presented(button.id());
            assert!(presented.is_some(), "{} is presented", button.id());
            if let Some((rect, _)) = presented {
                assert_eq!((rect[2], rect[3]), (LIGHT_SIZE, LIGHT_SIZE));
                assert!(
                    rect[0] > previous,
                    "{} follows the previous light",
                    button.id()
                );
                previous = rect[0];
            }
        }
    }
}
