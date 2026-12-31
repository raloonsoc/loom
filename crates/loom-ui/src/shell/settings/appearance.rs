use loom_domain::{
    AccentColor, ContrastPreference, Hue, MotionPreference, Settings, Theme, WindowMaterial,
};
use rune::{Align, Cursor, El, Spring, TextEdit, TextStyle, Tx, el, row};

use super::controls::{card, row as setting_row};
use crate::text_field::text_field;
use crate::theme::{FOCUS_RING_WIDTH, accent_color};
use crate::visual::disabled_segmented;
use crate::window_material::{offered_materials, usable_material};
use crate::{ActiveTheme, Choice, Palette, Rgba, Shell, hue_color, segmented};

const THEMES: [Choice<Theme>; 3] = [
    Choice {
        value: Theme::Light,
        id: "theme-light",
        label: "Light",
    },
    Choice {
        value: Theme::Dark,
        id: "theme-dark",
        label: "Dark",
    },
    Choice {
        value: Theme::System,
        id: "theme-system",
        label: "System",
    },
];

const CONTRASTS: [Choice<ContrastPreference>; 3] = [
    Choice {
        value: ContrastPreference::System,
        id: "contrast-system",
        label: "System",
    },
    Choice {
        value: ContrastPreference::Standard,
        id: "contrast-standard",
        label: "Standard",
    },
    Choice {
        value: ContrastPreference::Increased,
        id: "contrast-increased",
        label: "Increased",
    },
];

const MATERIALS: [Choice<WindowMaterial>; 3] = [
    Choice {
        value: WindowMaterial::Opaque,
        id: "material-opaque",
        label: "Opaque",
    },
    Choice {
        value: WindowMaterial::Blurred,
        id: "material-blurred",
        label: "Blurred",
    },
    Choice {
        value: WindowMaterial::Glass,
        id: "material-glass",
        label: "Glass",
    },
];

const MOTIONS: [Choice<MotionPreference>; 3] = [
    Choice {
        value: MotionPreference::System,
        id: "motion-system",
        label: "System",
    },
    Choice {
        value: MotionPreference::Always,
        id: "motion-always",
        label: "Always",
    },
    Choice {
        value: MotionPreference::Reduced,
        id: "motion-reduced",
        label: "Reduced",
    },
];

const THEME_LABEL: &str = "Appearance";
const THEME_DESCRIPTION: &str = "Applies to every window. System follows your operating system";
const CONTRAST_THEME_DESCRIPTION: &str = "Your system's contrast theme sets the colors";
const CONTRAST_LABEL: &str = "Contrast";
const CONTRAST_DESCRIPTION: &str = "System follows your accessibility settings";
const MATERIAL_LABEL: &str = "Window";
const MOTION_LABEL: &str = "Animations";
const MOTION_DESCRIPTION: &str = "System follows your accessibility settings";
const ACCENT_LABEL: &str = "Accent";
const ACCENT_DESCRIPTION: &str = "Colors play buttons, switches and progress";
const CUSTOM_DESCRIPTION: &str = "Any #rrggbb color, labels on it stay readable";
const MATERIAL_DESCRIPTION_NATIVE: &str = "Let the desktop show through";
const MATERIAL_DESCRIPTION_OPAQUE: &str =
    "Transparency is off on this system, so Loom stays opaque";
const MATERIAL_DESCRIPTION_CONTRAST: &str = "Contrast is increased, so Loom stays opaque";
const MATERIAL_DESCRIPTION_BLUR: &str = "Not available on this system, so Loom blurs instead";
const ACCENT_THEME_ID: &str = "accent-theme";
const CUSTOM_ACCENT_INPUT_ID: &str = "accent-custom";
const CUSTOM_LABEL: &str = "Custom color";
const CUSTOM_PLACEHOLDER: &str = "#rrggbb";

const SWATCH_GAP: f32 = 6.0;
const SWATCH_SIZE: f32 = 24.0;
const SWATCH_RADIUS: f32 = SWATCH_SIZE / 2.0;
const SWATCH_BORDER: f32 = 2.0;
const DOT_SIZE: f32 = 16.0;
const DOT_RADIUS: f32 = DOT_SIZE / 2.0;
const HALF_WIDTH: f32 = 0.5;
const CUSTOM_CONTROL_GAP: f32 = 8.0;
const CUSTOM_FIELD_WIDTH: f32 = 112.0;

const INPUT_HEIGHT: f32 = 36.0;
const INPUT_PADDING_X: f32 = 14.0;
const INPUT_RADIUS: f32 = INPUT_HEIGHT / 2.0;
const INPUT_BORDER: f32 = 1.0;
const INPUT_FONT_SIZE: f32 = 14.0;
const INPUT_LINE_HEIGHT: f32 = 20.0;
const INPUT_FOCUS_OFFSET: f32 = 1.0;
const INPUT_WEIGHT: f32 = 400.0;
const INPUT_FONT: TextStyle = TextStyle::new(INPUT_FONT_SIZE, INPUT_WEIGHT).lh(INPUT_LINE_HEIGHT);

pub(super) fn render(shell: &Shell, theme: &ActiveTheme, scale: f32) -> El {
    let settings = shell.settings;
    let palette = &theme.palette;
    card(
        [
            theme_row(settings.theme, theme, scale),
            setting_row(
                CONTRAST_LABEL,
                Some(CONTRAST_DESCRIPTION),
                segmented(
                    CONTRASTS,
                    settings.contrast,
                    theme,
                    scale,
                    on_select_contrast,
                ),
                palette,
                scale,
            ),
            material_row(settings.window_material, theme, scale),
            setting_row(
                MOTION_LABEL,
                Some(MOTION_DESCRIPTION),
                segmented(MOTIONS, settings.motion, theme, scale, on_select_motion),
                palette,
                scale,
            ),
        ]
        .into_iter()
        .chain(accent_rows(shell, theme, scale)),
        palette,
    )
}

fn theme_row(chosen: Theme, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let (description, control) = if palette.contrast.theme().is_some() {
        (
            CONTRAST_THEME_DESCRIPTION,
            disabled_segmented(THEMES, chosen, theme, scale),
        )
    } else {
        (
            THEME_DESCRIPTION,
            segmented(THEMES, chosen, theme, scale, on_select_theme),
        )
    };
    setting_row(THEME_LABEL, Some(description), control, palette, scale)
}

fn accent_rows(shell: &Shell, theme: &ActiveTheme, scale: f32) -> Vec<El> {
    let palette = &theme.palette;
    if palette.contrast.theme().is_some() {
        return vec![setting_row(
            ACCENT_LABEL,
            Some(CONTRAST_THEME_DESCRIPTION),
            el(),
            palette,
            scale,
        )];
    }
    vec![
        setting_row(
            ACCENT_LABEL,
            Some(ACCENT_DESCRIPTION),
            swatches(shell.settings.accent, palette),
            palette,
            scale,
        ),
        setting_row(
            CUSTOM_LABEL,
            Some(CUSTOM_DESCRIPTION),
            custom_accent_row(shell, theme),
            palette,
            scale,
        ),
    ]
}

fn material_row(chosen: WindowMaterial, theme: &ActiveTheme, scale: f32) -> El {
    let palette = &theme.palette;
    let offered = MATERIALS
        .into_iter()
        .filter(|choice| offered_materials().contains(&choice.value));
    let (description, control) = if palette.contrast.is_increased() {
        (
            MATERIAL_DESCRIPTION_CONTRAST,
            disabled_segmented(offered, chosen, theme, scale),
        )
    } else {
        (
            material_description(chosen),
            segmented(offered, chosen, theme, scale, on_select_material),
        )
    };
    setting_row(MATERIAL_LABEL, Some(description), control, palette, scale)
}

fn on_select_contrast(shell: &mut Shell, contrast: ContrastPreference, _: &mut Tx) {
    shell.change_settings(|settings: &mut Settings| settings.contrast = contrast);
}

fn on_select_theme(shell: &mut Shell, theme: Theme, tx: &mut Tx) {
    shell.change_look(|settings: &mut Settings| settings.theme = theme, tx);
}

fn on_select_material(shell: &mut Shell, material: WindowMaterial, tx: &mut Tx) {
    shell.change_look(
        |settings: &mut Settings| settings.window_material = material,
        tx,
    );
}

fn on_select_motion(shell: &mut Shell, motion: MotionPreference, tx: &mut Tx) {
    shell.change_look(|settings: &mut Settings| settings.motion = motion, tx);
}

pub(super) fn material_description(chosen: WindowMaterial) -> &'static str {
    let usable = usable_material(chosen);
    if usable == chosen {
        MATERIAL_DESCRIPTION_NATIVE
    } else if usable == WindowMaterial::Opaque {
        MATERIAL_DESCRIPTION_OPAQUE
    } else {
        MATERIAL_DESCRIPTION_BLUR
    }
}

pub(super) const fn swatch_id(hue: Hue) -> &'static str {
    match hue {
        Hue::Blue => "accent-blue",
        Hue::Purple => "accent-purple",
        Hue::Pink => "accent-pink",
        Hue::Red => "accent-red",
        Hue::Orange => "accent-orange",
        Hue::Yellow => "accent-yellow",
        Hue::Green => "accent-green",
        Hue::Teal => "accent-teal",
    }
}

fn swatches(selected: AccentColor, palette: &Palette) -> El {
    row()
        .items_center()
        .gap(SWATCH_GAP)
        .child(swatch(
            ACCENT_THEME_ID,
            AccentColor::Theme,
            selected == AccentColor::Theme,
            split_dot(palette.text, palette.page_background),
            palette,
        ))
        .children(Hue::ALL.map(|hue| {
            swatch(
                swatch_id(hue),
                AccentColor::Swatch(hue),
                selected == AccentColor::Swatch(hue),
                dot(hue_color(hue)),
                palette,
            )
        }))
}

fn swatch(
    key: &'static str,
    accent: AccentColor,
    selected: bool,
    dot: El,
    palette: &Palette,
) -> El {
    let ring = if selected {
        palette.text
    } else {
        palette.border
    };
    row()
        .key(key)
        .size(SWATCH_SIZE, SWATCH_SIZE)
        .center()
        .radius(SWATCH_RADIUS)
        .border_layout()
        .border(SWATCH_BORDER, ring.into())
        .cursor(Cursor::Pointer)
        .motion(Spring::NONE)
        .on_press(move |shell: &mut Shell, tx: &mut Tx| shell.pick_accent(accent, tx))
        .focusable(false)
        .child(dot)
}

fn dot(color: Rgba) -> El {
    el().size(DOT_SIZE, DOT_SIZE)
        .radius(DOT_RADIUS)
        .fill(color.into())
}

fn split_dot(left: Rgba, right: Rgba) -> El {
    row()
        .size(DOT_SIZE, DOT_SIZE)
        .radius(DOT_RADIUS)
        .clip_rounded(DOT_RADIUS)
        .child(el().w_frac(HALF_WIDTH).h_full().fill(left.into()))
        .child(el().w_frac(HALF_WIDTH).h_full().fill(right.into()))
}

fn custom_accent_row(shell: &Shell, theme: &ActiveTheme) -> El {
    let mut control = row().items_center().gap(CUSTOM_CONTROL_GAP);
    if let Some(color) = accent_color(shell.settings.accent)
        .filter(|_| matches!(shell.settings.accent, AccentColor::Custom(_)))
    {
        control = control.child(dot(color));
    }
    let colors = theme.card_input_colors();
    let input = text_field(
        &shell.settings_ui.custom_accent,
        INPUT_FONT,
        CUSTOM_LABEL,
        custom_accent_lens,
    )
    .key(CUSTOM_ACCENT_INPUT_ID)
    .placeholder(CUSTOM_PLACEHOLDER, colors.placeholder.into())
    .w_full()
    .h(INPUT_HEIGHT)
    .px(INPUT_PADDING_X)
    .align_y(Align::Center)
    .fill(colors.background.into())
    .border_layout()
    .border(INPUT_BORDER, colors.border.into())
    .radius(INPUT_RADIUS)
    .color(colors.foreground.into())
    .motion(Spring::NONE)
    .focus_border(colors.ring.into())
    .focus_ring(
        FOCUS_RING_WIDTH,
        INPUT_FOCUS_OFFSET,
        theme.focus_ring().into(),
    )
    .focus_ring_always()
    .on_input_change(|shell: &mut Shell, tx: &mut Tx| shell.on_custom_accent_typed(tx));
    control.child(row().w(CUSTOM_FIELD_WIDTH).child(input))
}

fn custom_accent_lens(shell: &mut Shell) -> &mut TextEdit {
    &mut shell.settings_ui.custom_accent
}
