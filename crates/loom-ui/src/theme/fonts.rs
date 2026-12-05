use std::borrow::Cow;

use gpui_kit::App;

pub const UI_FONT_FAMILY: &str = "Inter";

const INTER_FONTS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-Bold.ttf"),
];

fn inter_fonts() -> Vec<Cow<'static, [u8]>> {
    INTER_FONTS
        .iter()
        .map(|font| Cow::Borrowed(*font))
        .collect()
}

/// # Errors
///
/// Returns an error if the platform text system rejects the embedded fonts.
pub fn register_fonts(cx: &App) -> gpui_kit::Result<()> {
    cx.text_system().add_fonts(inter_fonts())
}
