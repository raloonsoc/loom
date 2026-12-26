use super::color::Rgba;

const CHANNEL_MAX: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Palette {
    pub page_background: Rgba,
    pub surface: Rgba,
    pub border: Rgba,
    pub icon_surface: Rgba,
    pub text: Rgba,
    pub muted_text: Rgba,
    pub danger: Rgba,
    pub danger_surface: Rgba,
    pub danger_border: Rgba,
    pub danger_text: Rgba,
    pub sidebar_background: Rgba,
    pub selected_background: Rgba,
    pub hover_background: Rgba,
    pub playing_accent: Rgba,
    pub positive_surface: Rgba,
    pub raised_surface: Rgba,
    pub sheet_surface: Rgba,
    pub sheet_panel: Rgba,
    pub switch_on: Rgba,
    pub switch_off: Rgba,
    pub switch_knob: Rgba,
    pub glass_top: Rgba,
    pub glass_bottom: Rgba,
    pub glass_edge: Rgba,
    pub glass_highlight: Rgba,
    pub shadow: Rgba,
    pub shadow_near: Rgba,
    pub line_track: Rgba,
    pub muted_control: Rgba,
    pub accent: Rgba,
    pub on_accent: Rgba,
}

pub const LIGHT: Palette = Palette {
    page_background: hex(0xf7f6_f3ff),
    surface: hex(0xffff_ffff),
    border: hex(0xebeb_ebff),
    icon_surface: hex(0xf4f4_f5ff),
    text: hex(0x1818_1bff),
    muted_text: hex(0x6868_6fff),
    danger: hex(0xef44_44ff),
    danger_surface: hex(0xfef2_f2ff),
    danger_border: hex(0xfeca_caff),
    danger_text: hex(0xb91c_1cff),
    sidebar_background: hex(0xfafa_faff),
    selected_background: hex(0xebeb_ebff),
    hover_background: hex(0xf1f1_f2ff),
    playing_accent: hex(0x5a9e_1aff),
    positive_surface: hex(0xecfd_f0ff),
    raised_surface: hex(0xffff_ffff),
    sheet_surface: hex(0xffff_ffff),
    sheet_panel: hex(0xfafa_faff),
    switch_on: hex(0x1818_1bff),
    switch_off: hex(0xe4e4_e7ff),
    switch_knob: hex(0xffff_ffff),
    glass_top: hex(0xffff_ffeb),
    glass_bottom: hex(0xf4f4_f6de),
    glass_edge: hex(0x0000_0012),
    glass_highlight: hex(0xffff_fff2),
    shadow: hex(0x0000_001c),
    shadow_near: hex(0x0000_000f),
    line_track: hex(0x1818_1b1f),
    muted_control: hex(0x7171_7aff),
    accent: hex(0x1818_1bff),
    on_accent: hex(0xffff_ffff),
};

pub const DARK: Palette = Palette {
    page_background: hex(0x0d0d_0fff),
    surface: hex(0x1717_1aff),
    border: hex(0x2626_2bff),
    icon_surface: hex(0x2222_26ff),
    text: hex(0xf5f5_f7ff),
    muted_text: hex(0xa8a8_b1ff),
    danger: hex(0xf871_71ff),
    danger_surface: hex(0x3115_15ff),
    danger_border: hex(0x6b1f_1fff),
    danger_text: hex(0xfca5_a5ff),
    sidebar_background: hex(0x1212_14ff),
    selected_background: hex(0x2c2c_32ff),
    hover_background: hex(0x1d1d_21ff),
    playing_accent: hex(0x8bd1_4aff),
    positive_surface: hex(0x1a2b_17ff),
    raised_surface: hex(0x2f2f_35ff),
    sheet_surface: hex(0x1111_13ff),
    sheet_panel: hex(0x1616_19ff),
    switch_on: hex(0x8bd1_4aff),
    switch_off: hex(0x3a3a_41ff),
    switch_knob: hex(0xffff_ffff),
    glass_top: hex(0x2626_2be6),
    glass_bottom: hex(0x1b1b_1fdb),
    glass_edge: hex(0xffff_ff17),
    glass_highlight: hex(0xffff_ff12),
    shadow: hex(0x0000_0080),
    shadow_near: hex(0x0000_004d),
    line_track: hex(0xffff_ff26),
    muted_control: hex(0xa8a8_b1ff),
    accent: hex(0xf5f5_f7ff),
    on_accent: hex(0x0d0d_0fff),
};

impl Palette {
    #[must_use]
    pub const fn translucent(self, shell: f32, pane: f32) -> Self {
        let mut palette = self;
        palette.page_background.a = shell;
        palette.sidebar_background.a = pane;
        palette.surface.a = pane;
        palette
    }
}

#[must_use]
pub(super) const fn hex(rgba: u32) -> Rgba {
    let [r, g, b, a] = rgba.to_be_bytes();
    Rgba {
        r: channel(r),
        g: channel(g),
        b: channel(b),
        a: channel(a),
    }
}

const fn channel(value: u8) -> f32 {
    value as f32 / CHANNEL_MAX
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::contrast::{contrast, luminance};

    const WHITE: u32 = 0xffff_ffff;
    const TRANSLUCENT_GREY: u32 = 0x7171_7a80;
    const TITLE_CONTRAST: f32 = 7.0;
    const SECONDARY_CONTRAST: f32 = 5.5;
    const SELECTION_OVER_HOVER: f32 = 1.15;
    const GPUI_SOURCE: &str = include_str!("../../../loom-ui/src/theme/palette.rs");
    const LIGHT_HEADER: &str = "pub(crate) const LIGHT: Palette = Palette {";
    const DARK_HEADER: &str = "pub(crate) const DARK: Palette = Palette {";
    const FIELD_COUNT: usize = 31;
    const CONVERSION_TOLERANCE: f32 = 1e-4;

    fn dark_backgrounds() -> [(&'static str, Rgba); 8] {
        [
            ("page", DARK.page_background),
            ("sidebar", DARK.sidebar_background),
            ("surface", DARK.surface),
            ("sheet", DARK.sheet_surface),
            ("sheet panel", DARK.sheet_panel),
            ("hover", DARK.hover_background),
            ("selected", DARK.selected_background),
            ("raised", DARK.raised_surface),
        ]
    }

    fn light_entries() -> [(&'static str, Rgba); FIELD_COUNT] {
        [
            ("page_background", LIGHT.page_background),
            ("surface", LIGHT.surface),
            ("border", LIGHT.border),
            ("icon_surface", LIGHT.icon_surface),
            ("text", LIGHT.text),
            ("muted_text", LIGHT.muted_text),
            ("danger", LIGHT.danger),
            ("danger_surface", LIGHT.danger_surface),
            ("danger_border", LIGHT.danger_border),
            ("danger_text", LIGHT.danger_text),
            ("sidebar_background", LIGHT.sidebar_background),
            ("selected_background", LIGHT.selected_background),
            ("hover_background", LIGHT.hover_background),
            ("playing_accent", LIGHT.playing_accent),
            ("positive_surface", LIGHT.positive_surface),
            ("raised_surface", LIGHT.raised_surface),
            ("sheet_surface", LIGHT.sheet_surface),
            ("sheet_panel", LIGHT.sheet_panel),
            ("switch_on", LIGHT.switch_on),
            ("switch_off", LIGHT.switch_off),
            ("switch_knob", LIGHT.switch_knob),
            ("glass_top", LIGHT.glass_top),
            ("glass_bottom", LIGHT.glass_bottom),
            ("glass_edge", LIGHT.glass_edge),
            ("glass_highlight", LIGHT.glass_highlight),
            ("shadow", LIGHT.shadow),
            ("shadow_near", LIGHT.shadow_near),
            ("line_track", LIGHT.line_track),
            ("muted_control", LIGHT.muted_control),
            ("accent", LIGHT.accent),
            ("on_accent", LIGHT.on_accent),
        ]
    }

    fn dark_entries() -> [(&'static str, Rgba); FIELD_COUNT] {
        [
            ("page_background", DARK.page_background),
            ("surface", DARK.surface),
            ("border", DARK.border),
            ("icon_surface", DARK.icon_surface),
            ("text", DARK.text),
            ("muted_text", DARK.muted_text),
            ("danger", DARK.danger),
            ("danger_surface", DARK.danger_surface),
            ("danger_border", DARK.danger_border),
            ("danger_text", DARK.danger_text),
            ("sidebar_background", DARK.sidebar_background),
            ("selected_background", DARK.selected_background),
            ("hover_background", DARK.hover_background),
            ("playing_accent", DARK.playing_accent),
            ("positive_surface", DARK.positive_surface),
            ("raised_surface", DARK.raised_surface),
            ("sheet_surface", DARK.sheet_surface),
            ("sheet_panel", DARK.sheet_panel),
            ("switch_on", DARK.switch_on),
            ("switch_off", DARK.switch_off),
            ("switch_knob", DARK.switch_knob),
            ("glass_top", DARK.glass_top),
            ("glass_bottom", DARK.glass_bottom),
            ("glass_edge", DARK.glass_edge),
            ("glass_highlight", DARK.glass_highlight),
            ("shadow", DARK.shadow),
            ("shadow_near", DARK.shadow_near),
            ("line_track", DARK.line_track),
            ("muted_control", DARK.muted_control),
            ("accent", DARK.accent),
            ("on_accent", DARK.on_accent),
        ]
    }

    fn parse_palette_block(header: &str) -> Result<Vec<(String, u32)>, Box<dyn std::error::Error>> {
        let block = GPUI_SOURCE
            .split_once(header)
            .ok_or_else(|| format!("missing {header}"))?
            .1
            .split_once("\n};")
            .ok_or_else(|| format!("unterminated {header}"))?
            .0;
        let mut entries = Vec::new();
        for line in block.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let entry = line
                .strip_suffix(',')
                .ok_or_else(|| format!("unexpected line {line}"))?;
            let (field, value) = entry
                .split_once(':')
                .ok_or_else(|| format!("unexpected line {line}"))?;
            let digits = value
                .trim()
                .strip_prefix("hex(0x")
                .and_then(|value| value.strip_suffix(')'))
                .ok_or_else(|| format!("unexpected value {value}"))?;
            let rgba = u32::from_str_radix(&digits.replace('_', ""), 16)?;
            entries.push((field.trim().to_owned(), rgba));
        }
        Ok(entries)
    }

    fn assert_palette_matches(
        header: &str,
        entries: &[(&str, Rgba); FIELD_COUNT],
    ) -> Result<(), Box<dyn std::error::Error>> {
        let parsed = parse_palette_block(header)?;
        let count = parsed.len();
        assert_eq!(count, FIELD_COUNT, "{header} lists {count} fields");
        for &(field, ours) in entries {
            let Some((_, raw)) = parsed.iter().find(|(name, _)| name.as_str() == field) else {
                return Err(format!("{header} is missing {field}").into());
            };
            assert_eq!(ours, hex(*raw), "{field} differs from the GPUI palette");
            let converted: rune::Color = ours.into();
            let expected = rune::Color::srgba(*raw);
            assert!(
                (converted.r - expected.r).abs() < CONVERSION_TOLERANCE
                    && (converted.g - expected.g).abs() < CONVERSION_TOLERANCE
                    && (converted.b - expected.b).abs() < CONVERSION_TOLERANCE
                    && (converted.a - expected.a).abs() < CONVERSION_TOLERANCE,
                "{field} does not convert to its rune::Color value"
            );
        }
        Ok(())
    }

    #[test]
    fn light_matches_the_gpui_palette() -> Result<(), Box<dyn std::error::Error>> {
        assert_palette_matches(LIGHT_HEADER, &light_entries())
    }

    #[test]
    fn dark_matches_the_gpui_palette() -> Result<(), Box<dyn std::error::Error>> {
        assert_palette_matches(DARK_HEADER, &dark_entries())
    }

    #[test]
    fn hex_encodes_each_byte_as_a_unit_channel() {
        assert_eq!(
            hex(WHITE),
            Rgba {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 1.0,
            }
        );
        let grey = hex(TRANSLUCENT_GREY);
        assert!((grey.r - f32::from(0x71_u8) / CHANNEL_MAX).abs() < f32::EPSILON);
        assert!((grey.g - f32::from(0x71_u8) / CHANNEL_MAX).abs() < f32::EPSILON);
        assert!((grey.b - f32::from(0x7a_u8) / CHANNEL_MAX).abs() < f32::EPSILON);
        assert!((grey.a - f32::from(0x80_u8) / CHANNEL_MAX).abs() < f32::EPSILON);
    }

    #[test]
    fn a_translucent_palette_only_thins_the_shell_layers() {
        let glass = LIGHT.translucent(0.8, 0.3);

        assert!((glass.page_background.a - 0.8).abs() < f32::EPSILON);
        assert!((glass.surface.a - 0.3).abs() < f32::EPSILON);
        assert!((glass.sidebar_background.a - 0.3).abs() < f32::EPSILON);
        assert_eq!(glass.text, LIGHT.text);
        assert_eq!(glass.glass_top, LIGHT.glass_top);
        assert_eq!(glass.sheet_surface, LIGHT.sheet_surface);
        assert_eq!(glass.sheet_panel, LIGHT.sheet_panel);
    }

    #[test]
    fn dark_text_stays_readable_on_every_dark_layer() {
        for (name, background) in dark_backgrounds() {
            assert!(
                contrast(DARK.text, background) >= TITLE_CONTRAST,
                "text on {name}"
            );
            assert!(
                contrast(DARK.muted_text, background) >= SECONDARY_CONTRAST,
                "muted text on {name}"
            );
        }
    }

    #[test]
    fn dark_layers_get_lighter_from_the_page_up() {
        let layers = [
            DARK.page_background,
            DARK.sidebar_background,
            DARK.surface,
            DARK.raised_surface,
        ];

        assert!(
            layers
                .windows(2)
                .all(|pair| luminance(pair[0]) < luminance(pair[1]))
        );
    }

    #[test]
    fn the_dark_selection_stands_out_from_hover() {
        assert!(contrast(DARK.selected_background, DARK.hover_background) >= SELECTION_OVER_HOVER);
    }
}
