use gpui_kit::Rgba;

const CHANNEL_MAX: f32 = 255.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Palette {
    pub(crate) page_background: Rgba,
    pub(crate) surface: Rgba,
    pub(crate) border: Rgba,
    pub(crate) icon_surface: Rgba,
    pub(crate) text: Rgba,
    pub(crate) muted_text: Rgba,
    pub(crate) danger: Rgba,
    pub(crate) danger_surface: Rgba,
    pub(crate) danger_border: Rgba,
    pub(crate) danger_text: Rgba,
    pub(crate) sidebar_background: Rgba,
    pub(crate) selected_background: Rgba,
    pub(crate) hover_background: Rgba,
    pub(crate) playing_accent: Rgba,
    pub(crate) positive_surface: Rgba,
    pub(crate) raised_surface: Rgba,
    pub(crate) sheet_surface: Rgba,
    pub(crate) sheet_panel: Rgba,
    pub(crate) switch_on: Rgba,
    pub(crate) switch_off: Rgba,
    pub(crate) switch_knob: Rgba,
    pub(crate) glass_top: Rgba,
    pub(crate) glass_bottom: Rgba,
    pub(crate) glass_edge: Rgba,
    pub(crate) glass_highlight: Rgba,
    pub(crate) shadow: Rgba,
    pub(crate) shadow_near: Rgba,
    pub(crate) line_track: Rgba,
    pub(crate) muted_control: Rgba,
    pub(crate) accent: Rgba,
    pub(crate) on_accent: Rgba,
}

pub(crate) const LIGHT: Palette = Palette {
    page_background: hex(0xf7f6_f3ff),
    surface: hex(0xffff_ffff),
    border: hex(0xebeb_ebff),
    icon_surface: hex(0xf4f4_f5ff),
    text: hex(0x1818_1bff),
    muted_text: hex(0x7171_7aff),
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

pub(crate) const DARK: Palette = Palette {
    page_background: hex(0x1111_13ff),
    surface: hex(0x1a1a_1dff),
    border: hex(0x2a2a_2eff),
    icon_surface: hex(0x2727_2aff),
    text: hex(0xf4f4_f5ff),
    muted_text: hex(0xa1a1_aaff),
    danger: hex(0xf871_71ff),
    danger_surface: hex(0x3b16_16ff),
    danger_border: hex(0x7f1d_1dff),
    danger_text: hex(0xfca5_a5ff),
    sidebar_background: hex(0x1515_17ff),
    selected_background: hex(0x2a2a_2eff),
    hover_background: hex(0x2222_25ff),
    playing_accent: hex(0x8bd1_4aff),
    positive_surface: hex(0x1c33_1cff),
    raised_surface: hex(0x3a3a_3fff),
    sheet_surface: hex(0x1a1a_1dff),
    sheet_panel: hex(0x1515_17ff),
    switch_on: hex(0x8bd1_4aff),
    switch_off: hex(0x3f3f_46ff),
    switch_knob: hex(0xffff_ffff),
    glass_top: hex(0x2c2c_30e6),
    glass_bottom: hex(0x1f1f_23db),
    glass_edge: hex(0xffff_ff1a),
    glass_highlight: hex(0xffff_ff14),
    shadow: hex(0x0000_0066),
    shadow_near: hex(0x0000_0040),
    line_track: hex(0xffff_ff2e),
    muted_control: hex(0xa1a1_aaff),
    accent: hex(0xf4f4_f5ff),
    on_accent: hex(0x1111_13ff),
};

impl Palette {
    pub(crate) const fn translucent(self, shell: f32, pane: f32) -> Self {
        let mut palette = self;
        palette.page_background.a = shell;
        palette.sidebar_background.a = pane;
        palette.surface.a = pane;
        palette
    }
}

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
    use gpui_kit::rgba;

    use super::*;

    const WHITE: u32 = 0xffff_ffff;
    const TRANSLUCENT_GREY: u32 = 0x7171_7a80;

    #[test]
    fn hex_matches_the_gpui_colour_parser() {
        assert_eq!(hex(WHITE), rgba(WHITE));
        assert_eq!(hex(TRANSLUCENT_GREY), rgba(TRANSLUCENT_GREY));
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
}
