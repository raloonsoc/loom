use rune::{Cursor, Cx, El, Spring, Tx, col, row, text};

use super::super::library::Browser;
use super::sheet::SheetScale;
use super::{Shell, lyrics, up_next};
use crate::visual::outline_selected;
use crate::{ActiveTheme, Palette, Rgba, Veil, veil};

pub(in crate::shell) const UP_NEXT_TAB_ID: &str = "sheet-tab-up-next";
pub(in crate::shell) const LYRICS_TAB_ID: &str = "sheet-tab-lyrics";
pub(in crate::shell) const SIDE_PANEL_KEY: &str = "now-playing-side-panel";
const UP_NEXT_LABEL: &str = "Up next";
const LYRICS_LABEL: &str = "Lyrics";

pub(super) const TABS_KEY: &str = "sheet-tabs";

const PANEL_PADDING_X: f32 = 8.0;
const PANEL_PADDING_RIGHT: f32 = 16.0;
const PANEL_PADDING_TOP: f32 = 20.0;
const TABS_INSET: f32 = 12.0;
const PANEL_BORDER: f32 = 1.0;
const PANEL_BORDER_SIDES: [f32; 4] = [0.0, 0.0, 0.0, PANEL_BORDER];
const TAB_PADDING_X: f32 = 16.0;
const TAB_HEIGHT: f32 = 32.0;
const TAB_STRIP_PADDING: f32 = 3.0;
const TAB_GAP: f32 = 2.0;
const TAB_TEXT_SIZE: f32 = 13.0;
const TAB_WEIGHT: f32 = 600.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(in crate::shell) enum PanelTab {
    #[default]
    UpNext,
    Lyrics,
}

impl PanelTab {
    const ALL: [Self; 2] = [Self::Lyrics, Self::UpNext];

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
    scale: SheetScale,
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
    let strip = row().pl(scale.px(TABS_INSET)).child(
        row()
            .key(TABS_KEY)
            .padding(scale.px(TAB_STRIP_PADDING))
            .gap(scale.px(TAB_GAP))
            .radius(scale.px(TAB_HEIGHT) / 2.0 + scale.px(TAB_STRIP_PADDING))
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
    let panel = col()
        .key(SIDE_PANEL_KEY)
        .w(scale.panel_width())
        .shrink_by(0.0)
        .h_full()
        .pl(scale.px(PANEL_PADDING_X))
        .pr(scale.px(PANEL_PADDING_RIGHT))
        .pt(scale.px(PANEL_PADDING_TOP));
    let panel = if palette.contrast.is_increased() {
        panel
            .border_layout()
            .border_sides(PANEL_BORDER_SIDES, palette.border.into())
            .fill(chrome.into())
    } else {
        panel
    };
    Some(
        panel
            .child(strip)
            .child(col().w_full().grow(1.0).min_h(0.0).child(content)),
    )
}

fn render_tab(
    tab: PanelTab,
    selected: bool,
    selected_surface: Rgba,
    palette: &Palette,
    scale: SheetScale,
) -> El {
    let label = text(tab.label())
        .font(scale.text(TAB_TEXT_SIZE, TAB_WEIGHT))
        .motion(Spring::NONE);
    let element = row()
        .key(tab.id())
        .px(scale.px(TAB_PADDING_X))
        .h(scale.px(TAB_HEIGHT))
        .items_center()
        .radius(scale.px(TAB_HEIGHT) / 2.0);
    if selected {
        outline_selected(element.fill(selected_surface.into()), palette)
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
    pub(in crate::shell) fn render_side_panel(
        &self,
        cx: &Cx<Shell>,
        theme: &ActiveTheme,
        scale: SheetScale,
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
