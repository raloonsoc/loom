use super::super::SettingsSection;
use super::{Opened, click, text_present, type_text};
use crate::fixtures::FakeLibrary;
use crate::{ActiveTheme, Appearance, hue_color};
use loom_domain::{AccentColor, HexColor, Hue, MotionPreference, Settings, Theme, WindowMaterial};

const DARK_THEME_ID: &str = "theme-dark";
const LIGHT_THEME_ID: &str = "theme-light";
const THEME_SYSTEM_ID: &str = "theme-system";
const OPAQUE_MATERIAL_ID: &str = "material-opaque";
const BLURRED_MATERIAL_ID: &str = "material-blurred";
const GLASS_MATERIAL_ID: &str = "material-glass";
const ALWAYS_ANIMATE_ID: &str = "motion-always";
const REDUCED_MOTION_ID: &str = "motion-reduced";
const MOTION_SYSTEM_ID: &str = "motion-system";
const ACCENT_THEME_ID: &str = "accent-theme";
const ACCENT_PINK_ID: &str = "accent-pink";
const CUSTOM_ACCENT_INPUT_ID: &str = "accent-custom";
const MIN_CONTRAST: f32 = 4.5;

fn active_theme(opened: &Opened, dark: bool) -> ActiveTheme {
    opened
        .runtime
        .state
        .active_theme(dark, crate::ContrastLevel::Standard)
}

fn hex(value: &str) -> HexColor {
    value
        .parse()
        .unwrap_or_else(|_| unreachable!("the hex color is valid"))
}

#[test]
fn choosing_dark_repaints_the_shell_and_survives_a_restart() {
    let mut opened = Opened::memory(
        FakeLibrary::default(),
        Settings {
            theme: Theme::Light,
            ..Settings::default()
        },
    );
    assert_eq!(active_theme(&opened, false).appearance, Appearance::Light);
    opened.open_section(SettingsSection::Appearance);
    assert!(text_present(&opened.runtime, "Appearance"));
    click(&mut opened.runtime, DARK_THEME_ID);
    assert_eq!(active_theme(&opened, false).appearance, Appearance::Dark);
    opened.pump();
    assert_eq!(opened.saved().theme, Theme::Dark);
    let reopened = opened.reopen(FakeLibrary::default());
    assert_eq!(active_theme(&reopened, false).appearance, Appearance::Dark);
    let mut light = opened.reopen(FakeLibrary::default());
    light.open_section(SettingsSection::Appearance);
    click(&mut light.runtime, LIGHT_THEME_ID);
    light.pump();
    assert_eq!(light.saved().theme, Theme::Light);
    assert_eq!(active_theme(&light, true).appearance, Appearance::Light);
    let mut system = Opened::memory(
        FakeLibrary::default(),
        Settings {
            theme: Theme::System,
            ..Settings::default()
        },
    );
    system.open_section(SettingsSection::Appearance);
    assert_eq!(active_theme(&system, true).appearance, Appearance::Dark);
    assert_eq!(active_theme(&system, false).appearance, Appearance::Light);
    click(&mut system.runtime, DARK_THEME_ID);
    click(&mut system.runtime, THEME_SYSTEM_ID);
    system.pump();
    assert_eq!(system.saved().theme, Theme::System);
}

#[test]
fn choosing_blurred_saves_it_and_makes_the_shell_translucent() {
    let mut opened = Opened::memory(
        FakeLibrary::default(),
        Settings {
            theme: Theme::Light,
            window_material: WindowMaterial::Opaque,
            ..Settings::default()
        },
    );
    opened.open_section(SettingsSection::Appearance);
    assert_eq!(active_theme(&opened, false).palette.page_background.a, 1.0);
    click(&mut opened.runtime, BLURRED_MATERIAL_ID);
    opened.pump();
    assert_eq!(opened.saved().window_material, WindowMaterial::Blurred);
    assert!(active_theme(&opened, false).palette.page_background.a < 1.0);
    assert_eq!(active_theme(&opened, false).kit_background().a, 0.0);
    click(&mut opened.runtime, OPAQUE_MATERIAL_ID);
    opened.pump();
    assert_eq!(opened.saved().window_material, WindowMaterial::Opaque);
    assert_eq!(active_theme(&opened, false).palette.page_background.a, 1.0);
}

#[test]
fn choosing_a_window_material_applies_window_transparency_at_once() {
    let mut opened = Opened::memory(
        FakeLibrary::default(),
        Settings {
            theme: Theme::Light,
            window_material: WindowMaterial::Opaque,
            ..Settings::default()
        },
    );
    opened.open_section(SettingsSection::Appearance);
    assert!(opened.runtime.host.window_transparent_request.is_none());

    opened.click(BLURRED_MATERIAL_ID);
    assert!(
        opened.runtime.host.window_transparent_request == Some(true)
            || opened
                .runtime
                .host
                .window_backdrop_request
                .is_some_and(rune::WindowBackdrop::is_active)
    );
    assert!(active_theme(&opened, false).palette.page_background.a < 1.0);
    crate::shell::test_support::settle(&mut opened.runtime);
    assert!(opened.runtime.elements().iter().any(|element| {
        element.key.as_deref() == Some(crate::window_material::WINDOW_TINT_KEY)
    }));

    opened.click(OPAQUE_MATERIAL_ID);
    assert_eq!(opened.runtime.host.window_transparent_request, Some(false));
    assert!(
        !opened
            .runtime
            .host
            .window_backdrop_request
            .is_some_and(rune::WindowBackdrop::is_active)
    );
    assert_eq!(active_theme(&opened, false).palette.page_background.a, 1.0);
    crate::shell::test_support::settle(&mut opened.runtime);
    assert!(opened.runtime.elements().iter().all(|element| {
        element.key.as_deref() != Some(crate::window_material::WINDOW_TINT_KEY)
    }));
}

#[test]
fn material_choices_follow_offered_materials_and_explain_fallbacks() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    assert!(opened.runtime.presented(OPAQUE_MATERIAL_ID).is_some());
    assert!(opened.runtime.presented(BLURRED_MATERIAL_ID).is_some());
    assert_eq!(
        opened.runtime.presented(GLASS_MATERIAL_ID).is_some(),
        crate::window_material::offered_materials().contains(&WindowMaterial::Glass)
    );
    assert!(text_present(
        &opened.runtime,
        "Let the desktop show through"
    ));
    assert!(text_present(&opened.runtime, "Window"));
    click(&mut opened.runtime, OPAQUE_MATERIAL_ID);
    assert!(text_present(
        &opened.runtime,
        "Let the desktop show through"
    ));
}

#[test]
fn choosing_an_accent_colors_the_play_buttons_and_stays_readable() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    assert!(text_present(&opened.runtime, "Accent"));
    assert!(text_present(&opened.runtime, "Custom color"));
    click(&mut opened.runtime, ACCENT_PINK_ID);
    opened.pump();
    assert_eq!(opened.saved().accent, AccentColor::Swatch(Hue::Pink));
    let palette = active_theme(&opened, false).palette;
    assert_eq!(palette.accent, hue_color(Hue::Pink));
    assert!(crate::contrast(palette.on_accent, palette.accent) >= MIN_CONTRAST);
    click(&mut opened.runtime, ACCENT_THEME_ID);
    opened.pump();
    assert_eq!(opened.saved().accent, AccentColor::Theme);
    let palette = active_theme(&opened, false).palette;
    assert_eq!(palette.accent, palette.text);
}

#[test]
fn accent_swatch_ids_exist_for_every_hue() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    for hue in Hue::ALL {
        let key = match hue {
            Hue::Blue => "accent-blue",
            Hue::Purple => "accent-purple",
            Hue::Pink => "accent-pink",
            Hue::Red => "accent-red",
            Hue::Orange => "accent-orange",
            Hue::Yellow => "accent-yellow",
            Hue::Green => "accent-green",
            Hue::Teal => "accent-teal",
        };
        assert!(opened.runtime.presented(key).is_some(), "missing {key}");
    }
}

#[test]
fn choosing_always_animates_even_when_the_system_reduces_motion() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    assert!(opened.runtime.state.reduces_motion(true));
    click(&mut opened.runtime, ALWAYS_ANIMATE_ID);
    opened.pump();
    assert_eq!(opened.saved().motion, MotionPreference::Always);
    assert!(!opened.runtime.state.reduces_motion(true));
    click(&mut opened.runtime, REDUCED_MOTION_ID);
    opened.pump();
    assert_eq!(opened.saved().motion, MotionPreference::Reduced);
    assert!(opened.runtime.state.reduces_motion(false));
    click(&mut opened.runtime, MOTION_SYSTEM_ID);
    opened.pump();
    assert_eq!(opened.saved().motion, MotionPreference::System);
    assert!(opened.runtime.state.reduces_motion(true));
    assert!(!opened.runtime.state.reduces_motion(false));
}

#[test]
fn typing_a_custom_color_saves_it_and_ignores_invalid_text() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    click(&mut opened.runtime, CUSTOM_ACCENT_INPUT_ID);
    type_text(&mut opened.runtime, "#ff00");
    opened.pump();
    assert_eq!(opened.store.saved().map(|s| s.accent), None);
    assert_eq!(opened.runtime.state.settings.accent, AccentColor::Theme);
    type_text(&mut opened.runtime, "aa");
    opened.pump();
    let expected = AccentColor::Custom(hex("#ff00aa"));
    assert_eq!(opened.saved().accent, expected);
    assert_eq!(
        active_theme(&opened, false).palette.accent,
        crate::accent_color(expected).unwrap_or_else(|| unreachable!("custom accent has a color"))
    );
}

#[test]
fn custom_color_input_opens_prefilled_when_reopening_with_custom_accent() {
    let settings = Settings {
        accent: AccentColor::Custom(hex("#102030")),
        ..Settings::default()
    };
    let mut opened = Opened::memory(FakeLibrary::default(), settings);
    opened.open_section(SettingsSection::Appearance);
    assert_eq!(
        opened.runtime.state.settings_ui.custom_accent.text,
        "#102030"
    );
}

#[test]
fn sections_match_spec_order_labels_subtitles_and_icons() {
    use crate::IconName;
    assert_eq!(
        SettingsSection::ALL,
        [
            SettingsSection::General,
            SettingsSection::Library,
            SettingsSection::Servers,
            SettingsSection::Playback,
            SettingsSection::Shortcuts,
            SettingsSection::Appearance,
            SettingsSection::Updates,
        ]
    );
    let expected = [
        (
            "General",
            "How Loom starts.",
            "settings-general",
            IconName::Settings,
        ),
        (
            "Library",
            "What Loom shows from your server.",
            "settings-library",
            IconName::Folder,
        ),
        (
            "Servers",
            "Subsonic and OpenSubsonic servers Loom streams from.",
            "settings-servers",
            IconName::Server,
        ),
        (
            "Playback",
            "How Loom plays your music.",
            "settings-playback",
            IconName::MusicNote,
        ),
        (
            "Shortcuts",
            "Keyboard shortcuts available anywhere in Loom.",
            "settings-shortcuts",
            IconName::Keyboard,
        ),
        (
            "Appearance",
            "Choose how Loom looks.",
            "settings-appearance",
            IconName::PaintBoard,
        ),
        (
            "Updates",
            "The version of Loom you run, and newer ones.",
            "settings-updates",
            IconName::Refresh,
        ),
    ];
    for (section, (label, subtitle, id, icon)) in SettingsSection::ALL.into_iter().zip(expected) {
        assert_eq!(section.label(), label);
        assert_eq!(section.subtitle(), subtitle);
        assert_eq!(section.entry_id(), id);
        assert_eq!(section.icon(), icon);
    }
}

#[test]
fn material_descriptions_explain_unusable_materials() {
    assert_eq!(
        super::super::appearance::material_description(WindowMaterial::Opaque),
        "Let the desktop show through"
    );
    assert_eq!(
        super::super::appearance::material_description(WindowMaterial::Blurred),
        "Let the desktop show through"
    );
    assert_eq!(
        super::super::appearance::material_description(WindowMaterial::Glass),
        "Not available on this system, so Loom blurs instead"
    );
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.runtime.update(|shell, tx| {
        shell.settings.window_material = WindowMaterial::Glass;
        shell.open_settings(SettingsSection::Appearance, tx);
    });
    opened.runtime.frame(0.0);
    assert!(text_present(
        &opened.runtime,
        "Not available on this system, so Loom blurs instead"
    ));
}

#[test]
fn invalid_continuation_after_valid_custom_color_keeps_last_valid_accent() {
    let mut opened = Opened::memory(FakeLibrary::default(), Settings::default());
    opened.open_section(SettingsSection::Appearance);
    click(&mut opened.runtime, CUSTOM_ACCENT_INPUT_ID);
    type_text(&mut opened.runtime, "#ff00aa");
    opened.pump();
    let valid = AccentColor::Custom(hex("#ff00aa"));
    assert_eq!(opened.saved().accent, valid);
    type_text(&mut opened.runtime, "g");
    opened.pump();
    assert_eq!(opened.saved().accent, valid);
    assert_eq!(opened.runtime.state.settings.accent, valid);
    assert_eq!(
        opened.runtime.state.settings_ui.custom_accent.text,
        "#ff00aag"
    );
}
