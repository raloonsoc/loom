use loom_domain::WindowMaterial;
use rune::{El, MacVisualEffectMaterial, MaterialParams, SystemMaterial, Tx, WindowBackdrop, el};

const WINDOW_MATERIAL_KEY: &str = "window-material";

pub(super) const fn backdrop(_: WindowMaterial) -> WindowBackdrop {
    WindowBackdrop::None
}

pub(super) const fn transparent(material: WindowMaterial) -> bool {
    material.is_translucent()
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

pub(super) fn apply(material: WindowMaterial, tx: &mut Tx) {
    tx.set_window_transparent(transparent(material));
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::{Env, MacVisualEffectMaterial, SystemMaterial};

    use crate::app;
    use crate::shell::INITIAL_SIZE;

    const FRAME_STEP: f64 = 1.0 / 60.0;
    const WINDOW_RECT: [f32; 4] = [0.0, 0.0, INITIAL_SIZE.0, INITIAL_SIZE.1];

    #[test]
    fn shell_material_switch_replaces_the_system_material_layer() {
        let mut runtime =
            app(WindowMaterial::Opaque, None).headless_runtime(INITIAL_SIZE, Env::default());
        runtime.frame(0.0);
        assert_eq!(runtime.system_materials(), []);

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Blurred, tx));
        runtime.frame(FRAME_STEP);
        let blurred = runtime.system_materials();
        assert_eq!(blurred.len(), 1);
        assert_eq!(
            blurred.first().map(|draw| (draw.material, draw.rect)),
            Some((SystemMaterial::Popover, WINDOW_RECT))
        );
        assert_eq!(
            blurred
                .first()
                .map(|draw| draw.params().get_macos_material()),
            Some(Some(MacVisualEffectMaterial::UnderWindowBackground))
        );

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Glass, tx));
        runtime.frame(FRAME_STEP);
        let glass = runtime.system_materials();
        assert_eq!(glass.len(), 1);
        assert_eq!(
            glass.first().map(|draw| (draw.material, draw.rect)),
            Some((SystemMaterial::Glass, WINDOW_RECT))
        );

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Opaque, tx));
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.system_materials(), []);
    }
}
