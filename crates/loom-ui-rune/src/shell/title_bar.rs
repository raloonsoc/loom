use rune::{Color, Cursor, Cx, El, Spring, Tx, icon, row, text};

use super::screen::{Page, Screen};
use super::settings::SettingsSection;
use super::sidebar::{LibraryView, SIDEBAR_WIDTH};
use super::{LibraryContent, Shell};
use crate::theme::gpui_text_style;
use crate::{ActiveTheme, IconName, LOGO};

mod window_frame;

const TITLE_BAR_KEY: &str = "title-bar";
const TITLE_BAR_BRAND_KEY: &str = "title-bar-brand";
const TITLE_BAR_MAIN_KEY: &str = "title-bar-main";
const TITLE_BAR_BREADCRUMB_KEY: &str = "title-bar-breadcrumb";
const TITLE_BAR_DRAG_KEY: &str = "title-bar-drag";
const TITLE_BAR_REFRESH_SLOT_KEY: &str = "title-bar-refresh-slot";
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
const TRAFFIC_LIGHT_X: f32 = 16.0;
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
const REFRESH_MARGIN_RIGHT: f32 = 8.0;
const REFRESH_SIZE: f32 = 32.0;
const REFRESH_RADIUS: f32 = 6.0;
const REFRESH_ICON_SIZE: f32 = 16.0;
const REFRESH_LABEL: &str = "Refresh library";
const GHOST_FOREGROUND_LIGHT: u32 = 0x1717_17ff;
const GHOST_FOREGROUND_DARK: u32 = 0xfafa_faff;
const GHOST_HOVER_LIGHT: u32 = 0xf5f5_f5ff;
const GHOST_HOVER_DARK: u32 = 0x2626_2680;
const GHOST_ACTIVE_LIGHT: u32 = 0xe5e5_e54d;
const GHOST_ACTIVE_DARK: u32 = 0x2f2f_2f4d;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Breadcrumb {
    pub root: &'static str,
    pub leaf: Option<String>,
    pub caption: Option<String>,
}

#[must_use]
pub(super) const fn titlebar() -> rune::Titlebar {
    rune::Titlebar::new(TITLE_BAR_HEIGHT)
        .traffic_lights(TRAFFIC_LIGHT_X, TRAFFIC_LIGHT_Y)
        .controls(window_frame::CONTROLS)
        .own_frame(window_frame::OWN_FRAME)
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
                if let Some(album) = &browser.album {
                    Some(album.title.clone())
                } else if let Some(artist) = &browser.artist {
                    Some(artist.title.clone())
                } else if let Some(filtered) = &browser.filtered {
                    Some(filtered.title.clone())
                } else {
                    browser.playlist.as_ref().map(|page| page.title.clone())
                }
            }
            LibraryContent::Connecting | LibraryContent::Failed(_) => None,
        };
        let caption = match (view, content, &leaf) {
            (LibraryView::Home, LibraryContent::Ready(browser), None) => {
                Some(browser.home_caption.clone())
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

    fn leave_breadcrumb_leaf(&mut self) {
        match &self.screen {
            Screen::Library {
                page: Page::Settings(_),
                ..
            } => self.open_settings(SettingsSection::default()),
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

pub(super) fn render(shell: &Shell, cx: &Cx<Shell>, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let bar = row()
        .key(TITLE_BAR_KEY)
        .w_full()
        .h(TITLE_BAR_HEIGHT)
        .items_center();
    match shell.breadcrumb() {
        Some(breadcrumb) => bar.child(render_brand(theme, scale)).child(
            row()
                .key(TITLE_BAR_MAIN_KEY)
                .grow(1.0)
                .min_w(0.0)
                .h_full()
                .items_center()
                .fill(palette.surface.into())
                .child(render_breadcrumb(breadcrumb, theme, scale))
                .child(
                    row()
                        .key(TITLE_BAR_DRAG_KEY)
                        .grow(1.0)
                        .h_full()
                        .window_drag(),
                )
                .children(shell.library_ready().then(|| render_refresh_button(theme)))
                .child(render_window_controls(cx)),
        ),
        None => bar
            .fill(palette.page_background.into())
            .child(
                row()
                    .key(TITLE_BAR_DRAG_KEY)
                    .grow(1.0)
                    .h_full()
                    .window_drag(),
            )
            .child(render_window_controls(cx)),
    }
}

fn render_brand(theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    row()
        .key(TITLE_BAR_BRAND_KEY)
        .w(SIDEBAR_WIDTH)
        .h_full()
        .shrink_by(0.0)
        .fill(palette.sidebar_background.into())
        .border_layout()
        .border_sides(BRAND_BORDER_SIDES, palette.border.into())
        .child(
            row()
                .grow(1.0)
                .h_full()
                .pl(window_frame::LEADING_INSET + BRAND_PADDING_LEFT)
                .items_center()
                .gap(BRAND_GAP)
                .window_drag()
                .child(icon(&LOGO, LOGO_SIZE).color(palette.text.into()))
                .child(
                    text(APP_NAME)
                        .font(gpui_text_style(BRAND_TEXT_SIZE, BRAND_TEXT_WEIGHT, scale))
                        .color(palette.text.into()),
                ),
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
        .on_press(|shell: &mut Shell, _: &mut Tx| shell.leave_breadcrumb_leaf())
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
        .px(BREADCRUMB_PADDING_X)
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
    let dark = theme.appearance.is_dark();
    let (foreground, hover, active) = if dark {
        (GHOST_FOREGROUND_DARK, GHOST_HOVER_DARK, GHOST_ACTIVE_DARK)
    } else {
        (
            GHOST_FOREGROUND_LIGHT,
            GHOST_HOVER_LIGHT,
            GHOST_ACTIVE_LIGHT,
        )
    };
    row()
        .key(TITLE_BAR_REFRESH_SLOT_KEY)
        .mr(REFRESH_MARGIN_RIGHT)
        .shrink_by(0.0)
        .child(
            row()
                .key(REFRESH_ID)
                .size(REFRESH_SIZE, REFRESH_SIZE)
                .center()
                .radius(REFRESH_RADIUS)
                .fill(Color::TRANSPARENT)
                .hover_fill(Color::srgba(hover))
                .press_fill(Color::srgba(active))
                .cursor(Cursor::Pointer)
                .motion(Spring::NONE)
                .focusable(true)
                .role("button")
                .label(REFRESH_LABEL)
                .on_press(|shell: &mut Shell, _: &mut Tx| shell.refresh_library())
                .child(
                    icon(IconName::Refresh.icon(), REFRESH_ICON_SIZE)
                        .color(Color::srgba(foreground)),
                ),
        )
}

fn render_window_controls(cx: &Cx<Shell>) -> El {
    row()
        .key(TITLE_BAR_CONTROLS_KEY)
        .h_full()
        .shrink_by(0.0)
        .pr(CONTROLS_PADDING_RIGHT)
        .items_center()
        .child(window_frame::window_controls(cx))
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::UNIX_EPOCH;

    use loom_domain::{Settings, StartView, Theme, WindowMaterial};
    use rune::{Color, Env, Runtime};

    use super::{
        BREADCRUMB_CAPTION_ID, BREADCRUMB_LEAF_ID, BREADCRUMB_ROOT_ID, Breadcrumb, REFRESH_ID,
        SETTINGS_ROOT, TITLE_BAR_BRAND_KEY, TITLE_BAR_KEY, TITLE_BAR_MAIN_KEY,
    };
    use crate::ServerConnector;
    use crate::fixtures::{FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary};
    use crate::shell::test_support::{
        click, library_runtime, open_library, pump, runtime_in, settle, startup,
    };
    use crate::shell::{Page, SettingsSection, Shell};

    fn albums_settings() -> Settings {
        Settings {
            start_view: StartView::Albums,
            theme: Theme::Light,
            window_material: WindowMaterial::Opaque,
            ..Settings::default()
        }
    }

    fn breadcrumb(runtime: &Runtime<Shell>) -> Option<Breadcrumb> {
        runtime.state.breadcrumb()
    }

    fn first_album_id(runtime: &Runtime<Shell>) -> Option<String> {
        let browser = runtime.state.browser()?;
        let list = browser.album_list(
            crate::shell::library::AlbumSlot::View(crate::LibraryView::Albums),
            browser.view_page(crate::LibraryView::Albums)?.id,
        )?;
        Some(list.albums.first()?.id.as_ref().to_owned())
    }

    #[test]
    fn the_title_bar_is_drawn_on_every_screen() {
        let mut connect = runtime_in(startup(), Env::default());
        connect.frame(0.0);
        assert!(connect.presented(TITLE_BAR_KEY).is_some());

        let Some((library, _executor, _connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            return;
        };
        assert!(library.presented(TITLE_BAR_KEY).is_some());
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
                        && element.rect[1] < 52.0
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
    fn the_library_title_bar_uses_the_sidebar_and_surface_colours() {
        use crate::theme::{DARK, LIGHT};

        for (theme, palette) in [(Theme::Light, LIGHT), (Theme::Dark, DARK)] {
            let settings = Settings {
                start_view: StartView::Albums,
                theme,
                window_material: WindowMaterial::Opaque,
                ..Settings::default()
            };
            let Some((mut runtime, _executor, _connector)) =
                open_library(FakeLibrary::default(), settings)
            else {
                return;
            };
            runtime.frame(0.0);
            let elements = runtime.elements();
            let fill = |key: &str| {
                elements
                    .iter()
                    .find(|element| element.key.as_deref() == Some(key))
                    .map(|element| element.fill)
            };
            let expected_brand: Color = palette.sidebar_background.into();
            let expected_main: Color = palette.surface.into();
            assert_eq!(fill(TITLE_BAR_BRAND_KEY), Some(expected_brand));
            assert_eq!(fill(TITLE_BAR_MAIN_KEY), Some(expected_main));
            assert_eq!(
                runtime.presented(TITLE_BAR_BRAND_KEY).map(|(rect, _)| rect),
                Some([0.0, 0.0, 232.0, 52.0])
            );
            assert_eq!(
                runtime.presented(TITLE_BAR_MAIN_KEY).map(|(rect, _)| rect),
                Some([232.0, 0.0, 1048.0, 52.0])
            );
            assert_eq!(
                runtime.presented(REFRESH_ID).map(|(rect, _)| rect),
                Some([1224.0, 10.0, 32.0, 32.0])
            );
        }
    }

    #[test]
    fn the_title_bar_names_the_open_album_and_returns_to_the_grid() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            return;
        };
        let Some(album) = first_album_id(&runtime) else {
            return;
        };
        click(&mut runtime, &album);
        settle(&mut runtime);

        assert_eq!(
            breadcrumb(&runtime),
            Some(Breadcrumb {
                root: "Albums",
                leaf: Some(FIRST_ALBUM_TITLE.to_owned()),
                caption: None,
            })
        );
        assert!(runtime.presented(BREADCRUMB_LEAF_ID).is_some());

        click(&mut runtime, BREADCRUMB_ROOT_ID);
        settle(&mut runtime);
        assert_eq!(
            breadcrumb(&runtime),
            Some(Breadcrumb {
                root: "Albums",
                leaf: None,
                caption: None,
            })
        );
        assert!(runtime.presented(BREADCRUMB_LEAF_ID).is_none());
        assert!(
            runtime
                .state
                .browser()
                .is_some_and(|browser| browser.album.is_none())
        );
    }

    #[test]
    fn home_shows_the_date_caption() {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::default()));
        let connection: Arc<dyn ServerConnector> = connector;
        let Some((mut runtime, executor)) = library_runtime(connection, Settings::default()) else {
            return;
        };
        runtime.set_wall_time(UNIX_EPOCH);
        pump(&mut runtime, &executor);
        settle(&mut runtime);

        assert_eq!(
            breadcrumb(&runtime),
            Some(Breadcrumb {
                root: "Home",
                leaf: None,
                caption: Some("THURSDAY · JAN 1".to_owned()),
            })
        );
        assert!(runtime.presented(BREADCRUMB_CAPTION_ID).is_some());
    }

    #[test]
    fn the_settings_breadcrumb_names_the_section_and_the_root_returns_to_general() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            return;
        };
        runtime.update(|shell, _| shell.open_settings(SettingsSection::Appearance));
        settle(&mut runtime);
        assert_eq!(
            breadcrumb(&runtime),
            Some(Breadcrumb {
                root: SETTINGS_ROOT,
                leaf: Some(SettingsSection::Appearance.label().to_owned()),
                caption: None,
            })
        );
        assert_eq!(
            runtime.state.screen_page(),
            Some(Page::Settings(SettingsSection::Appearance))
        );
        click(&mut runtime, BREADCRUMB_ROOT_ID);
        settle(&mut runtime);
        assert_eq!(
            runtime.state.screen_page(),
            Some(Page::Settings(SettingsSection::General))
        );
    }

    #[test]
    fn the_refresh_button_is_only_in_the_ready_library() {
        let connector = Arc::new(FakeConnector::with_library(FakeLibrary::default()));
        let connection: Arc<dyn ServerConnector> = connector;
        let Some((mut runtime, executor)) = library_runtime(connection, albums_settings()) else {
            return;
        };
        runtime.frame(0.0);
        assert!(runtime.state.browser().is_none());
        assert!(runtime.presented(REFRESH_ID).is_none());
        assert!(runtime.presented(TITLE_BAR_BRAND_KEY).is_some());

        pump(&mut runtime, &executor);
        settle(&mut runtime);
        assert!(runtime.presented(REFRESH_ID).is_some());
        runtime.update(|shell, _| shell.open_settings(SettingsSection::General));
        settle(&mut runtime);
        assert!(runtime.presented(REFRESH_ID).is_none());
    }

    #[test]
    fn clicking_the_breadcrumb_keeps_focus() {
        let Some((mut runtime, _executor, _connector)) =
            open_library(FakeLibrary::default(), albums_settings())
        else {
            return;
        };
        let Some(album) = first_album_id(&runtime) else {
            return;
        };
        click(&mut runtime, &album);
        settle(&mut runtime);
        runtime.update(|_, tx| tx.focus(REFRESH_ID, false));
        runtime.frame(0.0);
        assert_eq!(runtime.presented_focus_key(), Some(REFRESH_ID));

        click(&mut runtime, BREADCRUMB_ROOT_ID);
        runtime.frame(0.0);
        assert_eq!(runtime.presented_focus_key(), Some(REFRESH_ID));
        assert_eq!(breadcrumb(&runtime).map(|crumb| crumb.leaf), Some(None));
    }
}
