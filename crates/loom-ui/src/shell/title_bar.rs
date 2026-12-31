use loom_domain::SidebarMode;
use rune::{Cursor, Cx, El, Spring, Tx, icon, row, text};

use super::immersive::Immersion;
use super::player_bar::{NOW_PLAYING_LABEL, Sheet};
use super::screen::{Page, Screen};
use super::settings::SettingsSection;
use super::sidebar::{LibraryView, SIDEBAR_PADDING, rail};
use super::{LibraryContent, Shell};
use crate::keymap::{REFRESH_LIBRARY_KEYS, TOGGLE_SIDEBAR_KEYS, shortcut_keycaps};
use crate::theme::{FOCUS_RING_WIDTH, TRANSPARENT, gpui_text_style, hex};
use crate::visual::button_press;
use crate::visual::hoverable_button;
use crate::{ActiveTheme, ButtonColors, IconName, LOGO, Palette, Rgba};

mod album_layout;
mod filter;
pub(super) mod window_frame;

#[cfg(test)]
pub(in crate::shell) use filter::FILTER_CLEAR_ID;

const TITLE_BAR_KEY: &str = "title-bar";
pub(super) const TITLE_BAR_BRAND_KEY: &str = "title-bar-brand";
pub(super) const TITLE_BAR_MAIN_KEY: &str = "title-bar-main";
const TITLE_BAR_BREADCRUMB_KEY: &str = "title-bar-breadcrumb";
const TITLE_BAR_DRAG_KEY: &str = "title-bar-drag";
const TITLE_BAR_REFRESH_SLOT_KEY: &str = "title-bar-refresh-slot";
const TITLE_BAR_SIDEBAR_SLOT_KEY: &str = "title-bar-sidebar-slot";
const TITLE_BAR_CONTROLS_KEY: &str = "title-bar-controls";
pub(super) const BREADCRUMB_ROOT_ID: &str = "title-bar-root";
pub(super) const BREADCRUMB_LEAF_ID: &str = "title-bar-leaf";
pub(super) const REFRESH_ID: &str = "title-bar-refresh";
pub(super) const BREADCRUMB_CAPTION_ID: &str = "title-bar-caption";
const APP_NAME: &str = "Loom";
const BREADCRUMB_SEPARATOR: &str = "/";
const SETTINGS_ROOT: &str = "Settings";
const HOME_ROOT: &str = "Home";

const TITLE_BAR_HEIGHT: f32 = 52.0;
pub(super) const TRAFFIC_LIGHT_X: f32 = SIDEBAR_PADDING;
pub(super) const TRAFFIC_LIGHTS_WIDTH: f32 = 60.0;
const TRAFFIC_LIGHT_Y: f32 = 20.0;
const BRAND_PADDING_LEFT: f32 = 20.0;
const CONTROLS_PADDING_RIGHT: f32 = 16.0;
const BRAND_GAP: f32 = 10.0;
const LOGO_SIZE: f32 = 24.0;
const BRAND_TEXT_SIZE: f32 = 15.0;
const BRAND_TEXT_WEIGHT: f32 = 600.0;
const BRAND_BORDER_SIDES: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
const BREADCRUMB_PADDING_X: f32 = 24.0;
const BREADCRUMB_GAP: f32 = 8.0;
const BREADCRUMB_SIZE: f32 = 14.0;
const BREADCRUMB_WEIGHT: f32 = 400.0;
const CAPTION_SIZE: f32 = 11.0;
const CAPTION_WEIGHT: f32 = 400.0;
const BUTTON_MARGIN: f32 = 8.0;
const BUTTON_SIZE: f32 = 32.0;
const BUTTON_RADIUS: f32 = 6.0;
const BUTTON_ICON_SIZE: f32 = 16.0;
const REFRESH_LABEL: &str = "Refresh library";
const GHOST_FOREGROUND_LIGHT: Rgba = hex(0x1717_17ff);
const GHOST_FOREGROUND_DARK: Rgba = hex(0xfafa_faff);
const GHOST_HOVER_LIGHT: Rgba = hex(0xf5f5_f5ff);
const GHOST_HOVER_DARK: Rgba = hex(0x2626_2680);
const GHOST_ACTIVE_LIGHT: Rgba = hex(0xe5e5_e5b3);
const GHOST_ACTIVE_DARK: Rgba = hex(0x2f2f_2fb3);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breadcrumb {
    pub root: &'static str,
    pub leaf: Option<String>,
    pub caption: Option<String>,
}

#[must_use]
pub(super) fn page_height(cx: &Cx<Shell>) -> f32 {
    cx.window_height() - TITLE_BAR_HEIGHT
}

#[must_use]
pub(super) const fn titlebar() -> rune::Titlebar {
    let frame = window_frame::WindowFrame::current();
    rune::Titlebar::new(TITLE_BAR_HEIGHT)
        .traffic_lights(TRAFFIC_LIGHT_X, TRAFFIC_LIGHT_Y)
        .controls(frame.host_controls())
        .own_frame(frame.own_frame())
}

impl Shell {
    pub(crate) fn breadcrumb(&self) -> Option<Breadcrumb> {
        let Screen::Library { page, content, .. } = &self.screen else {
            return None;
        };
        let view = match page {
            Page::Library(view) => *view,
            Page::Settings(section) => {
                return Some(Breadcrumb {
                    root: SETTINGS_ROOT,
                    leaf: Some(section.label().to_owned()),
                    caption: None,
                });
            }
        };
        let leaf = match content {
            LibraryContent::Ready(browser) => {
                if browser.sheet() != Sheet::Closed {
                    Some(NOW_PLAYING_LABEL.to_owned())
                } else if let Some(album) = &browser.album {
                    album.title.clone()
                } else if let Some(artist) = &browser.artist {
                    artist.title.clone()
                } else if let Some(filtered) = &browser.filtered {
                    Some(filtered.title.clone())
                } else {
                    browser
                        .playlist
                        .as_ref()
                        .and_then(|page| page.title.clone())
                }
            }
            LibraryContent::Connecting | LibraryContent::Failed(_) => None,
        };
        let caption = match (view, content, &leaf) {
            (LibraryView::Home, LibraryContent::Ready(browser), None) => {
                browser.home_caption.clone()
            }
            _ => None,
        };
        Some(Breadcrumb {
            root: match view {
                LibraryView::Home => HOME_ROOT,
                _ => view.label(),
            },
            leaf,
            caption,
        })
    }

    fn leave_breadcrumb_leaf(&mut self, tx: &mut Tx) {
        if let Screen::Library {
            content: LibraryContent::Ready(browser),
            ..
        } = &self.screen
            && browser.sheet() == Sheet::Open
        {
            self.collapse_now_playing(tx);
            return;
        }
        match &self.screen {
            Screen::Library {
                page: Page::Settings(_),
                ..
            } => self.open_settings(SettingsSection::default(), tx),
            Screen::Library { .. } | Screen::Connect(_) => self.close_detail(),
        }
    }

    fn library_ready(&self) -> bool {
        matches!(
            self.screen,
            Screen::Library {
                page: Page::Library(_),
                content: LibraryContent::Ready(_),
                ..
            }
        )
    }
}

pub(super) fn render(
    shell: &Shell,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    immersion: Immersion,
) -> El {
    render_on(
        shell,
        cx,
        theme,
        scale,
        window_frame::WindowFrame::current(),
        immersion,
    )
}

pub(super) fn render_on(
    shell: &Shell,
    cx: &Cx<Shell>,
    theme: &ActiveTheme,
    scale: f32,
    frame: window_frame::WindowFrame,
    immersion: Immersion,
) -> El {
    let palette = &theme.palette;
    let bar = row()
        .key(TITLE_BAR_KEY)
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .items_center();
    match shell.breadcrumb() {
        Some(breadcrumb) => {
            let sheet_closed = shell
                .browser()
                .is_none_or(|browser| browser.sheet() == Sheet::Closed);
            bar.child(render_brand(
                cx,
                shell.settings.sidebar,
                immersion,
                theme,
                scale,
                frame,
            ))
            .child(
                row()
                    .key(TITLE_BAR_MAIN_KEY)
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .items_center()
                    .fill(immersion.chrome(palette.page_surface).into())
                    .child(render_sidebar_toggle(shell.settings.sidebar, theme))
                    .child(render_breadcrumb(
                        breadcrumb,
                        &immersion.theme(theme),
                        scale,
                    ))
                    .child(
                        row()
                            .key(TITLE_BAR_DRAG_KEY)
                            .grow(1.0)
                            .h_full()
                            .window_drag(),
                    )
                    .children(filter::render(shell, theme).filter(|_| sheet_closed))
                    .children(album_layout::render(shell, theme).filter(|_| sheet_closed))
                    .children(shell.render_update_pill(theme, scale))
                    .children(shell.library_ready().then(|| render_refresh_button(theme)))
                    .child(render_window_controls(&theme.palette, cx, frame)),
            )
        }
        None => bar
            .fill(palette.page_background.into())
            .child(
                row()
                    .key(TITLE_BAR_DRAG_KEY)
                    .grow(1.0)
                    .h_full()
                    .window_drag(),
            )
            .children(shell.render_update_pill(theme, scale))
            .child(render_window_controls(&theme.palette, cx, frame)),
    }
}

fn render_brand(
    cx: &Cx<Shell>,
    mode: SidebarMode,
    immersion: Immersion,
    theme: &ActiveTheme,
    scale: f32,
    frame: window_frame::WindowFrame,
) -> El {
    let palette = &theme.palette;
    let compact = mode.is_compact();
    let logo = (!compact || !frame.shows_host_controls(cx)).then(|| {
        rail::icon_slot(
            TITLE_BAR_BRAND_KEY,
            mode,
            LOGO_SIZE,
            BRAND_PADDING_LEFT - SIDEBAR_PADDING,
            icon(&LOGO, LOGO_SIZE).color(palette.text.into()),
        )
    });
    row()
        .key(TITLE_BAR_BRAND_KEY)
        .animated_width(rail::width(mode), rail::slide())
        .clip_corners([0.0; 4])
        .h_full()
        .shrink_by(0.0)
        .fill(immersion.chrome(palette.sidebar_background).into())
        .border_layout()
        .border_sides(
            BRAND_BORDER_SIDES,
            immersion.chrome(palette.chrome_line).into(),
        )
        .child(
            row()
                .grow(1.0)
                .h_full()
                .pl(frame.leading_inset(cx) + BRAND_PADDING_LEFT)
                .items_center()
                .gap(BRAND_GAP)
                .window_drag()
                .children(logo)
                .children((!compact).then(|| {
                    text(APP_NAME)
                        .font(gpui_text_style(BRAND_TEXT_SIZE, BRAND_TEXT_WEIGHT, scale))
                        .color(palette.text.into())
                })),
        )
}

fn render_breadcrumb(breadcrumb: Breadcrumb, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let clickable = breadcrumb.leaf.is_some();
    let root_color = if clickable {
        palette.muted_text
    } else {
        palette.text
    };
    let root_text = text(breadcrumb.root)
        .font(gpui_text_style(BREADCRUMB_SIZE, BREADCRUMB_WEIGHT, scale))
        .color(root_color.into());
    let root_text = if clickable {
        root_text.group_color(palette.text.into())
    } else {
        root_text
    };
    let root = row()
        .key(BREADCRUMB_ROOT_ID)
        .shrink_by(0.0)
        .keeps_text_selection()
        .motion(Spring::NONE)
        .cursor(if clickable {
            Cursor::Pointer
        } else {
            Cursor::Default
        })
        .on_press(|shell: &mut Shell, tx: &mut Tx| shell.leave_breadcrumb_leaf(tx))
        .child(root_text);
    let root = if clickable {
        root.hover_group_pointer()
    } else {
        root
    };
    let text_style = gpui_text_style(BREADCRUMB_SIZE, BREADCRUMB_WEIGHT, scale);
    let caption_style = gpui_text_style(CAPTION_SIZE, CAPTION_WEIGHT, scale);
    let mut breadcrumb_el = row()
        .key(TITLE_BAR_BREADCRUMB_KEY)
        .h_full()
        .shrink_by(0.0)
        .pl(BREADCRUMB_GAP)
        .pr(BREADCRUMB_PADDING_X)
        .items_center()
        .gap(BREADCRUMB_GAP)
        .child(root);
    if let Some(leaf) = breadcrumb.leaf {
        breadcrumb_el = breadcrumb_el
            .child(
                text(BREADCRUMB_SEPARATOR)
                    .font(text_style)
                    .color(palette.muted_text.into()),
            )
            .child(
                text(leaf)
                    .key(BREADCRUMB_LEAF_ID)
                    .font(text_style)
                    .color(palette.text.into()),
            );
    }
    if let Some(caption) = breadcrumb.caption {
        breadcrumb_el = breadcrumb_el.child(
            text(caption)
                .key(BREADCRUMB_CAPTION_ID)
                .font(caption_style)
                .color(palette.muted_text.into()),
        );
    }
    breadcrumb_el
}

fn render_refresh_button(theme: &ActiveTheme) -> El {
    row()
        .key(TITLE_BAR_REFRESH_SLOT_KEY)
        .mr(BUTTON_MARGIN)
        .shrink_by(0.0)
        .child(icon_button(
            REFRESH_ID,
            IconName::Refresh,
            REFRESH_LABEL,
            REFRESH_LIBRARY_KEYS,
            theme,
            |shell, tx| shell.refresh_library_at(tx.wall_time()),
        ))
}

fn render_sidebar_toggle(mode: SidebarMode, theme: &ActiveTheme) -> El {
    row()
        .key(TITLE_BAR_SIDEBAR_SLOT_KEY)
        .ml(BUTTON_MARGIN)
        .shrink_by(0.0)
        .child(icon_button(
            rail::TOGGLE_SIDEBAR_ID,
            IconName::Sidebar,
            rail::toggle_label(mode),
            TOGGLE_SIDEBAR_KEYS,
            theme,
            Shell::toggle_sidebar,
        ))
}

fn ghost_colors(theme: &ActiveTheme) -> ButtonColors {
    if theme.palette.contrast.theme().is_some() {
        return theme.outline_button_colors();
    }
    let (label, hover, active) = if theme.appearance.is_dark() {
        (GHOST_FOREGROUND_DARK, GHOST_HOVER_DARK, GHOST_ACTIVE_DARK)
    } else {
        (
            GHOST_FOREGROUND_LIGHT,
            GHOST_HOVER_LIGHT,
            GHOST_ACTIVE_LIGHT,
        )
    };
    ButtonColors {
        base: TRANSPARENT,
        hover,
        active,
        label,
        hover_edge: None,
    }
}

fn icon_button(
    key: &'static str,
    glyph: IconName,
    label: &'static str,
    keys: &str,
    theme: &ActiveTheme,
    on_press: fn(&mut Shell, &mut Tx),
) -> El {
    let colors = ghost_colors(theme);
    button_press(
        hoverable_button(row(), &colors)
            .key(key)
            .size(BUTTON_SIZE, BUTTON_SIZE)
            .center()
            .radius(BUTTON_RADIUS)
            .cursor(Cursor::Default)
            .motion(Spring::NONE)
            .focusable(true)
            .keyboard_focus_only()
            .preserve_focus_on_press(true)
            .tab_always(true)
            .press_on_return()
            .focus_ring(FOCUS_RING_WIDTH, 0.0, theme.focus_ring().into())
            .role("button")
            .label(label)
            .help(label)
            .help_keys(shortcut_keycaps(keys))
            .on_press(on_press)
            .child(icon(glyph.icon(), BUTTON_ICON_SIZE).color(colors.label.into())),
    )
}

fn render_window_controls(
    palette: &Palette,
    cx: &Cx<Shell>,
    frame: window_frame::WindowFrame,
) -> El {
    row()
        .key(TITLE_BAR_CONTROLS_KEY)
        .h_full()
        .shrink_by(0.0)
        .pr(CONTROLS_PADDING_RIGHT)
        .items_center()
        .child(frame.window_controls(palette, cx))
}

#[cfg(test)]
mod tests;
