use loom_domain::WindowMaterial;
use rune::{El, MacVisualEffectMaterial, MaterialParams, SystemMaterial, WindowBackdrop, el};

const WINDOW_MATERIAL_KEY: &str = "window-material";

pub(super) const fn backdrop(_: WindowMaterial) -> WindowBackdrop {
    WindowBackdrop::None
}

pub(super) fn layer(material: WindowMaterial) -> Option<El> {
    let (material, params) = match material {
        WindowMaterial::Opaque => return None,
        WindowMaterial::Blurred => (
            SystemMaterial::Popover,
            MaterialParams::new().macos_material(MacVisualEffectMaterial::UnderWindowBackground),
        ),
        WindowMaterial::Glass => (SystemMaterial::Glass, MaterialParams::new()),
    };
    Some(
        el().key(WINDOW_MATERIAL_KEY)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .system_material_with(material, params),
    )
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::{Env, SystemMaterial};

    use crate::app;
    use crate::shell::INITIAL_SIZE;

    const FRAME_STEP: f64 = 1.0 / 60.0;

    #[test]
    fn shell_material_switch_replaces_the_system_material_layer() {
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(runtime.system_materials(), []);

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Glass, tx));
        runtime.frame(FRAME_STEP);
        let glass = runtime.system_materials();
        assert_eq!(glass.len(), 1);
        assert_eq!(
            glass.first().map(|draw| draw.material),
            Some(SystemMaterial::Glass)
        );

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Opaque, tx));
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.system_materials(), []);
    }
}
