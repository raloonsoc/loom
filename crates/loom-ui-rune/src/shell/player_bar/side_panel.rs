use rune::{Cursor, Cx, El, Spring, Tx, col, row, text};

use super::{Player, Shell, up_next};
use crate::shell::library::Browser;
use crate::shell::immersive::Immersion;
use crate::theme::{ActiveTheme, Veil, gpui_text_style, veil};

pub(in crate::shell) const UP_NEXT_TAB_KEY: &str = "sheet-tab-up-next";
pub(in crate::shell) const LYRICS_TAB_KEY: &str = "sheet-tab-lyrics";
const SIDE_PANEL_KEY: &str = "now-playing-panel";
const UP_NEXT_LABEL: &str = "Up next";
const LYRICS_LABEL: &str = "Lyrics";

const PANEL_WIDTH: f32 = 460.0;
const PANEL_PADDING: f32 = 20.0;
const TAB_PADDING_X: f32 = 12.0;
const TAB_PADDING_Y: f32 = 6.0;
const TAB_STRIP_PADDING: f32 = 3.0;
const TAB_RADIUS: f32 = 8.0;
const TAB_TEXT_SIZE: f32 = 14.0;
const MEDIUM: f32 = 500.0;
const PANEL_BORDER: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum PanelTab {
    #[default]
    UpNext,
    Lyrics,
}

impl PanelTab {
    const ALL: [Self; 2] = [Self::UpNext, Self::Lyrics];

    const fn key(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_TAB_KEY,
            Self::Lyrics => LYRICS_TAB_KEY,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_LABEL,
            Self::Lyrics => LYRICS_LABEL,
        }
    }
}

impl Shell {
    pub(super) fn show_panel(&mut self, tab: PanelTab, tx: &mut Tx) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        let Some(player) = self
            .browser_owned_mut(owner)
            .and_then(|browser| browser.player.as_mut())
        else {
            return;
        };
        player.panel = tab;
        drop(player);
        self.load_lyrics(owner, tx);
    }
}

pub(super) fn render(
    _shell: &Shell,
    browser: &Browser,
    player: &Player,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    immersion: Immersion,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let panel = col()
        .key(SIDE_PANEL_KEY)
        .w(PANEL_WIDTH)
        .shrink_by(0.0)
        .h_full()
        .padding(PANEL_PADDING)
        .border_layout()
        .border_sides(PANEL_BORDER, palette.border.into())
        .fill(immersion.chrome(palette.sheet_panel).into())
        .transition(rune::Transition::none())
        .child(render_tabs(player, theme, immersion, scale));
    match player.panel {
        PanelTab::UpNext => up_next::render(panel, browser, player, cx, theme, scale),
        PanelTab::Lyrics => super::lyrics::render(player, panel, cx, theme, scale),

    }
}

fn render_tabs(
    player: &Player,
    theme: &ActiveTheme,
    immersion: Immersion,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let (strip, selected) = if immersion.backdrop {
        (veil(palette, Veil::Faint), veil(palette, Veil::Strong))
    } else {
        (palette.selected_background, palette.raised_surface)
    };
    row().child(
        row()
            .padding(TAB_STRIP_PADDING)
            .radius(TAB_RADIUS)
            .fill(strip.into())
            .children(
                PanelTab::ALL
                    .into_iter()
                    .map(|tab| render_tab(tab, player.panel == tab, selected, theme, scale)),
            ),
    )
}

fn render_tab(
    tab: PanelTab,
    selected: bool,
    selected_surface: crate::Rgba,
    theme: &ActiveTheme,
    scale: f32,
) -> El {
    let palette = &theme.palette;
    let label = text(tab.label()).font(gpui_text_style(TAB_TEXT_SIZE, MEDIUM, scale));
    let label = if selected {
        label.color(palette.text.into())
    } else {
        label.color(palette.muted_text.into())
    };
    let tab_el = row()
        .key(tab.key())
        .px(TAB_PADDING_X)
        .py(TAB_PADDING_Y)
        .radius(TAB_RADIUS)
        .motion(Spring::NONE)
        .child(label);
    if selected {
        tab_el.fill(selected_surface.into())
    } else {
        tab_el
            .cursor(Cursor::Pointer)
            .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.show_panel(tab, tx))
    }
}
