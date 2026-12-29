use rune::{Cursor, Cx, El, Spring, Tx, col, row, text};

use super::super::library::Browser;
use super::{Shell, lyrics, up_next};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, Palette, Rgba, Veil, veil};

pub(in crate::shell) const UP_NEXT_TAB_ID: &str = "sheet-tab-up-next";
pub(in crate::shell) const LYRICS_TAB_ID: &str = "sheet-tab-lyrics";
pub(in crate::shell) const SIDE_PANEL_KEY: &str = "now-playing-side-panel";
const UP_NEXT_LABEL: &str = "Up next";
const LYRICS_LABEL: &str = "Lyrics";

const PANEL_WIDTH: f32 = 460.0;
const PANEL_PADDING: f32 = 20.0;
const PANEL_BORDER: f32 = 1.0;
const PANEL_BORDER_SIDES: [f32; 4] = [0.0, 0.0, 0.0, PANEL_BORDER];
const TAB_PADDING_X: f32 = 12.0;
const TAB_PADDING_Y: f32 = 6.0;
const TAB_STRIP_PADDING: f32 = 3.0;
const TAB_RADIUS: f32 = 8.0;
const TAB_TEXT_SIZE: f32 = 14.0;
const MEDIUM: f32 = 500.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::shell) enum PanelTab {
    #[default]
    UpNext,
    Lyrics,
}

impl PanelTab {
    const ALL: [Self; 2] = [Self::UpNext, Self::Lyrics];

    const fn id(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_TAB_ID,
            Self::Lyrics => LYRICS_TAB_ID,
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::UpNext => UP_NEXT_LABEL,
            Self::Lyrics => LYRICS_LABEL,
        }
    }
}

fn render(
    browser: &Browser,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    backdrop: bool,
    chrome: Rgba,
) -> Option<El> {
    let player = browser.player.as_ref()?;
    let palette = &theme.palette;
    let (strip, selected) = if backdrop {
        (veil(palette, Veil::Faint), veil(palette, Veil::Strong))
    } else {
        (palette.selected_background, palette.raised_surface)
    };
    let tabs =
        PanelTab::ALL.map(|tab| render_tab(tab, player.panel == tab, selected, palette, scale));
    let strip = row().child(
        row()
            .padding(TAB_STRIP_PADDING)
            .radius(TAB_RADIUS)
            .fill(strip.into())
            .children(tabs),
    );
    let content = match player.panel {
        PanelTab::UpNext => up_next::render(browser, player, cx, palette, scale),
        PanelTab::Lyrics => lyrics::render(
            player,
            col().w_full().grow(1.0).min_h(0.0),
            cx,
            theme,
            scale,
        ),
    };
    Some(
        col()
            .key(SIDE_PANEL_KEY)
            .w(PANEL_WIDTH)
            .shrink_by(0.0)
            .h_full()
            .padding(PANEL_PADDING)
            .border_layout()
            .border_sides(PANEL_BORDER_SIDES, palette.border.into())
            .fill(chrome.into())
            .child(strip)
            .child(col().w_full().grow(1.0).min_h(0.0).child(content)),
    )
}

fn render_tab(
    tab: PanelTab,
    selected: bool,
    selected_surface: Rgba,
    palette: &Palette,
    scale: f32,
) -> El {
    let label = text(tab.label())
        .font(gpui_text_style(TAB_TEXT_SIZE, MEDIUM, scale))
        .motion(Spring::NONE);
    let element = row()
        .key(tab.id())
        .px(TAB_PADDING_X)
        .py(TAB_PADDING_Y)
        .items_center()
        .radius(TAB_RADIUS);
    if selected {
        element
            .fill(selected_surface.into())
            .child(label.color(palette.text.into()))
    } else {
        element
            .motion(Spring::NONE)
            .cursor(Cursor::Pointer)
            .wheel_passes_below()
            .role("button")
            .label(tab.label())
            .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.show_panel(tab, tx))
            .child(label.color(palette.muted_text.into()))
    }
}

impl Shell {
    #[must_use]
    pub fn render_side_panel(
        &self,
        cx: &Cx<Shell>,
        theme: &ActiveTheme,
        scale: f32,
        backdrop: bool,
        chrome: Rgba,
    ) -> Option<El> {
        let browser = self.browser()?;
        render(browser, cx, theme, scale, backdrop, chrome)
    }

    pub(in crate::shell) fn show_panel(&mut self, tab: PanelTab, tx: &mut Tx) {
        let Some(owner) = self.browser().map(|browser| browser.id) else {
            return;
        };
        if let Some(player) = self.player_mut() {
            player.panel = tab;
        }
        self.load_lyrics(owner, tx);
    }
}
