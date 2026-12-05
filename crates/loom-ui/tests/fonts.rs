use std::io::{Error, ErrorKind};

use gpui_kit::{TestAppContext, TestDispatcher, font};
use loom_ui::{UI_FONT_FAMILY, register_fonts};

const EXPECTED_FAMILY: &str = "Inter";
const TEST_SEED: u64 = 0;

fn main() -> gpui_kit::Result<()> {
    let text_system = gpui_kit::platform::current_platform(true).text_system();
    let cx =
        TestAppContext::build_with_text_system(TestDispatcher::new(TEST_SEED), None, text_system);

    cx.update(|cx| register_fonts(cx))?;

    let resolved = cx.update(|cx| {
        let text_system = cx.text_system();
        let font_id = text_system.resolve_font(&font(UI_FONT_FAMILY));
        text_system
            .get_font_for_id(font_id)
            .map(|font| font.family.to_string())
    });
    let family = resolved.ok_or_else(|| {
        Error::new(
            ErrorKind::NotFound,
            "the UI font family did not resolve to a font",
        )
    })?;

    if family != EXPECTED_FAMILY {
        return Err(Error::new(
            ErrorKind::InvalidData,
            format!("the UI font resolved to {family}, expected {EXPECTED_FAMILY}"),
        )
        .into());
    }

    Ok(())
}
