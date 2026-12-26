pub const UI_FONT_FAMILY: &str = "Inter";
pub const MONO_FONT_FAMILY: &str = "ui-monospace";
pub const FONT_FAMILIES: (&str, &str) = (UI_FONT_FAMILY, MONO_FONT_FAMILY);

const INTER_FONTS: [&[u8]; 4] = [
    include_bytes!("../../../../assets/fonts/inter/Inter-Regular.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-Medium.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-SemiBold.ttf"),
    include_bytes!("../../../../assets/fonts/inter/Inter-Bold.ttf"),
];

pub const FONTS: &[&[u8]] = &INTER_FONTS;

#[cfg(test)]
mod tests {
    use rune::{App, AppSpec, Cx, El, Env, Family, TextStyle, col, row, text};

    use super::*;

    const WINDOW_SIZE: (f32, f32) = (900.0, 400.0);
    const SAMPLE: &str = "Loom plays every track at the right weight";
    const TEXT_SIZE: f32 = 40.0;
    const WEIGHTS: [(f32, &str); 4] = [
        (400.0, "weight-400"),
        (500.0, "weight-500"),
        (600.0, "weight-600"),
        (700.0, "weight-700"),
    ];

    struct FontSheet {
        sample: &'static str,
        weights: [(f32, &'static str); 4],
    }

    fn initial_state() -> FontSheet {
        FontSheet {
            sample: SAMPLE,
            weights: WEIGHTS,
        }
    }

    fn view(sheet: &FontSheet, _cx: &mut Cx<FontSheet>) -> El {
        let mut root = col().items_start();
        for (weight, key) in sheet.weights {
            root = root.child(
                row()
                    .key(key)
                    .child(text(sheet.sample).font(TextStyle::new(TEXT_SIZE, weight))),
            );
        }
        root
    }

    #[test]
    fn every_weight_has_its_own_face() -> Result<(), Box<dyn std::error::Error>> {
        let spec = AppSpec {
            fonts: FONTS,
            families: FONT_FAMILIES,
            ..AppSpec::new("Fonts", WINDOW_SIZE, initial_state, view)
        };
        let mut runtime = App::new(spec).headless_runtime(WINDOW_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(
            runtime.text.resolved_family(Family::Sans).as_deref(),
            Some(UI_FONT_FAMILY)
        );

        let mut widths = Vec::with_capacity(WEIGHTS.len());
        for (_, key) in WEIGHTS {
            let (rect, _) = runtime
                .presented(key)
                .ok_or_else(|| format!("{key} was not presented"))?;
            widths.push(rect[2]);
        }

        for pair in widths.windows(2) {
            assert!(
                pair[0] < pair[1],
                "weights fall back to one face: {widths:?}"
            );
        }
        Ok(())
    }
}
