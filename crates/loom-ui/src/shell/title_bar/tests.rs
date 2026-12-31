use std::sync::Arc;
use std::time::UNIX_EPOCH;

use jiff::tz::TimeZone;
use loom_domain::{Settings, StartView, Theme, WindowMaterial};
use rune::{Color, Env, Runtime};

use super::window_frame::WindowFrame;
use super::{
    BREADCRUMB_CAPTION_ID, BREADCRUMB_LEAF_ID, BREADCRUMB_ROOT_ID, Breadcrumb, REFRESH_ID,
    SETTINGS_ROOT, TITLE_BAR_BRAND_KEY, TITLE_BAR_KEY, TITLE_BAR_MAIN_KEY,
};
use crate::ServerConnector;
use crate::fixtures::{FIRST_ALBUM_TITLE, FakeConnector, FakeLibrary};
use crate::shell::library::{PAGE_LAYER_ID, home_caption};
use crate::shell::test_support::{
    click, library_runtime, open_library, open_library_on_frame, pump, runtime_in, settle, startup,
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
fn the_title_bar_sits_at_the_top_of_every_screen() {
    let mut connect = runtime_in(startup(), Env::default());
    connect.frame(0.0);
    assert_eq!(
        connect.presented(TITLE_BAR_KEY).map(|(rect, _)| rect),
        Some([0.0, 0.0, 1280.0, 52.0])
    );

    let Some((library, _executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    assert_eq!(
        library.presented(TITLE_BAR_KEY).map(|(rect, _)| rect),
        Some([0.0, 0.0, 1280.0, 52.0])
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
fn the_library_title_bar_shows_the_page_and_keeps_the_window_buttons_in_their_place() {
    use crate::theme::{DARK, LIGHT};

    const MACOS_REFRESH: [f32; 4] = [1224.0, 10.0, 32.0, 32.0];
    const OWN_CONTROLS_REFRESH: [f32; 4] = [1172.0, 10.0, 32.0, 32.0];
    const FRAMES: [(WindowFrame, [f32; 4]); 2] = [
        (WindowFrame::Macos, MACOS_REFRESH),
        (WindowFrame::OwnControls, OWN_CONTROLS_REFRESH),
    ];
    const LIGHTS: [&str; 3] = ["window-minimize", "window-maximize", "window-close"];

    for (theme, palette) in [(Theme::Light, LIGHT), (Theme::Dark, DARK)] {
        for (frame, refresh) in FRAMES {
            let settings = Settings {
                start_view: StartView::Albums,
                theme,
                window_material: WindowMaterial::Opaque,
                ..Settings::default()
            };
            let Some((mut runtime, _executor, _connector)) =
                open_library_on_frame(frame, FakeLibrary::default(), settings)
            else {
                unreachable!("the test setup is available");
            };
            runtime.frame(0.0);
            let elements = runtime.elements();
            let fill = |key: &str| {
                elements
                    .iter()
                    .find(|element| element.key.as_deref() == Some(key))
                    .map(|element| element.fill)
            };
            let page: Color = palette.page_surface.into();
            assert_eq!(fill(PAGE_LAYER_ID), Some(page), "{frame:?}");
            for key in [TITLE_BAR_BRAND_KEY, TITLE_BAR_MAIN_KEY] {
                assert_eq!(fill(key), Some(Color::TRANSPARENT), "{frame:?} {key}");
            }
            assert_eq!(
                runtime.presented(TITLE_BAR_BRAND_KEY).map(|(rect, _)| rect),
                Some([9.0, 9.0, 222.0, 34.0]),
                "{frame:?}"
            );
            assert_eq!(
                runtime.presented(TITLE_BAR_MAIN_KEY).map(|(rect, _)| rect),
                Some([240.0, 0.0, 1040.0, 52.0]),
                "{frame:?}"
            );
            assert_eq!(
                runtime.presented(REFRESH_ID).map(|(rect, _)| rect),
                Some(refresh),
                "{frame:?}"
            );
            for id in LIGHTS {
                assert_eq!(
                    runtime.presented(id).is_some(),
                    frame == WindowFrame::OwnControls,
                    "{frame:?}: {id}"
                );
            }
        }
    }
}

#[test]
fn the_logo_takes_the_place_of_the_macos_buttons_in_full_screen() {
    const LOGO_SLOT: &str = "title-bar-brand-slot";
    const BESIDE_THE_BUTTONS: f32 = 96.0;
    const IN_LINE_WITH_THE_ENTRIES: f32 = 28.0;

    let logo_left =
        |runtime: &Runtime<Shell>| runtime.presented(LOGO_SLOT).map(|(rect, _)| rect[0]);
    let Some((mut runtime, _executor, _connector)) = open_library_on_frame(
        WindowFrame::Macos,
        FakeLibrary::default(),
        albums_settings(),
    ) else {
        unreachable!("the test setup is available");
    };
    assert_eq!(logo_left(&runtime), Some(BESIDE_THE_BUTTONS));

    runtime.set_full_screen(true);
    settle(&mut runtime);
    assert_eq!(logo_left(&runtime), Some(IN_LINE_WITH_THE_ENTRIES));

    runtime.update(Shell::toggle_sidebar);
    settle(&mut runtime);
    assert!(
        logo_left(&runtime).is_some(),
        "the rail has room for the logo"
    );

    runtime.set_full_screen(false);
    settle(&mut runtime);
    assert_eq!(logo_left(&runtime), None, "the buttons are back");
}

#[test]
fn the_title_bar_names_the_open_album_and_returns_to_the_grid() {
    let Some((mut runtime, executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let Some(album) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, &album);
    pump(&mut runtime, &executor);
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
        unreachable!("the test setup is available");
    };
    runtime.set_wall_time(UNIX_EPOCH);
    pump(&mut runtime, &executor);
    settle(&mut runtime);

    assert_eq!(
        breadcrumb(&runtime),
        Some(Breadcrumb {
            root: "Home",
            leaf: None,
            caption: home_caption(UNIX_EPOCH, TimeZone::system()),
        })
    );
    assert!(runtime.presented(BREADCRUMB_CAPTION_ID).is_some());
}

#[test]
fn the_settings_breadcrumb_names_the_section_and_the_root_returns_to_general() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::Appearance, tx));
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
        unreachable!("the test setup is available");
    };
    runtime.frame(0.0);
    assert!(runtime.state.browser().is_none());
    assert!(runtime.presented(REFRESH_ID).is_none());
    assert!(runtime.presented(TITLE_BAR_BRAND_KEY).is_some());

    pump(&mut runtime, &executor);
    settle(&mut runtime);
    assert!(runtime.presented(REFRESH_ID).is_some());
    runtime.update(|shell, tx| shell.open_settings(SettingsSection::General, tx));
    settle(&mut runtime);
    assert!(runtime.presented(REFRESH_ID).is_none());
}

#[test]
fn clicking_the_breadcrumb_keeps_focus() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    let Some(album) = first_album_id(&runtime) else {
        unreachable!("the test setup is available");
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

#[test]
fn translucent_windows_keep_the_theme_tint_over_the_material() {
    use loom_domain::{AccentColor, WindowMaterial};

    use crate::window_material::WINDOW_TINT_KEY;
    use crate::{ActiveTheme, Appearance};

    for material in [WindowMaterial::Blurred, WindowMaterial::Glass] {
        let mut startup = startup();
        startup.settings.window_material = material;
        let theme = ActiveTheme::new(
            Appearance::Dark,
            crate::window_material::usable_material(material),
            AccentColor::Theme,
            crate::ContrastLevel::Standard,
        );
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

#[test]
fn clicking_refresh_leaves_the_focus_where_it_was() {
    let Some((mut runtime, _executor, _connector)) =
        open_library(FakeLibrary::default(), albums_settings())
    else {
        unreachable!("the test setup is available");
    };
    click(&mut runtime, REFRESH_ID);
    assert_eq!(runtime.presented_focus_key(), None);

    runtime.update(|_, tx| tx.focus(REFRESH_ID, false));
    runtime.frame(0.0);
    click(&mut runtime, REFRESH_ID);
    assert_eq!(runtime.presented_focus_key(), Some(REFRESH_ID));
}
