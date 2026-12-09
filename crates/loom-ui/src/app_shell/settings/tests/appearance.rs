use super::*;

const READABLE_CONTRAST: f32 = 4.5;
const PARTIAL_HEX: &str = "#ff00";
const HEX_REST: &str = "aa";

#[gpui::test]
fn choosing_dark_repaints_the_shell_and_survives_a_restart(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    cx.update(|cx| {
        apply_theme(
            Theme::Light,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            WindowAppearance::Light,
            cx,
        )
    });

    open_section(cx, &opened, SettingsSection::Appearance);
    assert!(click(cx, opened.window, DARK_THEME_ID).is_some());

    assert_eq!(cx.read(active_appearance), Appearance::Dark);
    assert!(
        cx.read(|cx| KitTheme::global(cx).mode.is_dark()),
        "the input fields and buttons turn dark too"
    );
    assert_eq!(saved(&settings).theme, Theme::Dark);

    cx.update(|cx| {
        apply_theme(
            Theme::Light,
            WindowMaterial::Opaque,
            AccentColor::Theme,
            WindowAppearance::Light,
            cx,
        )
    });
    let restarted = open(cx, &settings);
    assert!(restarted.is_some(), "the library opens again");
    assert_eq!(cx.read(active_appearance), Appearance::Dark);
}

#[gpui::test]
fn choosing_blurred_saves_it_and_makes_the_shell_translucent(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    let shell_alpha = |cx: &TestAppContext| cx.read(|cx| palette(cx).page_background.a);
    let kit_alpha = |cx: &TestAppContext| cx.read(|cx| KitTheme::global(cx).tokens.background.a);
    assert!((shell_alpha(cx) - 1.0).abs() < f32::EPSILON);

    open_section(cx, &opened, SettingsSection::Appearance);
    assert!(click(cx, opened.window, BLURRED_MATERIAL_ID).is_some());

    assert_eq!(saved(&settings).window_material, WindowMaterial::Blurred);
    assert!(shell_alpha(cx) < 1.0, "the desktop shows through the shell");
    assert!(
        kit_alpha(cx).abs() < f32::EPSILON,
        "nothing paints under the shell"
    );

    assert!(click(cx, opened.window, OPAQUE_MATERIAL_ID).is_some());

    assert_eq!(saved(&settings).window_material, WindowMaterial::Opaque);
    assert!((shell_alpha(cx) - 1.0).abs() < f32::EPSILON);
    assert!((kit_alpha(cx) - 1.0).abs() < f32::EPSILON);
}

#[gpui::test]
fn choosing_an_accent_colors_the_play_buttons_and_stays_readable(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    let accent = |cx: &TestAppContext| {
        cx.read(|cx| {
            let colors = palette(cx);
            (
                colors.accent,
                colors.on_accent,
                colors.text,
                KitTheme::global(cx).button_primary,
            )
        })
    };

    open_section(cx, &opened, SettingsSection::Appearance);
    assert!(click(cx, opened.window, swatch_id(Hue::Pink)).is_some());

    let (pink, label, _, primary) = accent(cx);
    assert_eq!(saved(&settings).accent, AccentColor::Swatch(Hue::Pink));
    assert_eq!(pink, hue_color(Hue::Pink));
    assert!(contrast(label, pink) >= READABLE_CONTRAST);
    assert_eq!(primary, Hsla::from(pink));

    assert!(click(cx, opened.window, ACCENT_THEME_ID).is_some());

    let (monochrome, _, text, _) = accent(cx);
    assert_eq!(saved(&settings).accent, AccentColor::Theme);
    assert_eq!(monochrome, text);
}

#[gpui::test]
fn choosing_always_animates_even_when_the_system_reduces_motion(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    cx.update(|cx| cx.set_reduce_motion(true));

    open_section(cx, &opened, SettingsSection::Appearance);
    assert!(click(cx, opened.window, ALWAYS_ANIMATE_ID).is_some());

    assert_eq!(saved(&settings).motion, MotionPreference::Always);
    assert!(!cx.read(App::reduce_motion));

    assert!(click(cx, opened.window, REDUCED_MOTION_ID).is_some());

    assert_eq!(saved(&settings).motion, MotionPreference::Reduced);
    assert!(cx.read(App::reduce_motion));
}

#[gpui::test]
fn typing_a_custom_color_saves_it_and_ignores_invalid_text(cx: &mut TestAppContext) {
    let settings = Arc::new(MemorySettings::default());
    let opened = open(cx, &settings);
    assert!(opened.is_some(), "the library opens");
    let Some(opened) = opened else { return };
    open_section(cx, &opened, SettingsSection::Appearance);
    let mut type_text = |text: &str| {
        let typed = cx.update_window(opened.window, |_, window, cx| {
            window.click(CUSTOM_ACCENT_INPUT_ID, cx);
            window.input(text, cx);
        });
        cx.run_until_parked();
        typed.is_ok()
    };

    assert!(type_text(PARTIAL_HEX));
    assert_eq!(saved(&settings).accent, AccentColor::Theme);

    assert!(type_text(HEX_REST));
    assert_eq!(
        saved(&settings).accent.to_string(),
        format!("{PARTIAL_HEX}{HEX_REST}")
    );
}
