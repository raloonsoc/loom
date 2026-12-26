use std::ffi::{CStr, c_char, c_void};

use loom_domain::WindowMaterial;
use rune::{El, MacVisualEffectMaterial, MaterialParams, SystemMaterial, Tx, WindowBackdrop, el};

use super::SystemMaterials;

const WINDOW_MATERIAL_KEY: &str = "window-material";
const NS_WORKSPACE: &CStr = c"NSWorkspace";
const NS_GLASS_EFFECT_VIEW: &CStr = c"NSGlassEffectView";
const SHARED_WORKSPACE: &CStr = c"sharedWorkspace";
const REDUCE_TRANSPARENCY: &CStr = c"accessibilityDisplayShouldReduceTransparency";

#[link(name = "objc")]
unsafe extern "C" {
    fn objc_getClass(name: *const c_char) -> *mut c_void;
    fn sel_registerName(name: *const c_char) -> *mut c_void;
    fn objc_msgSend();
}

type PtrMessage = unsafe extern "C" fn(*mut c_void, *mut c_void) -> *mut c_void;
type BoolMessage = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i8;

pub(super) const OFFERED: &[WindowMaterial] = &[
    WindowMaterial::Opaque,
    WindowMaterial::Blurred,
    WindowMaterial::Glass,
];

pub(super) fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: !reduce_transparency(),
        blur: true,
        native: has_glass().then_some(WindowMaterial::Glass),
    }
}

fn has_glass() -> bool {
    // SAFETY: `NS_GLASS_EFFECT_VIEW` is a NUL-terminated C string; `objc_getClass`
    // only reads it and returns a borrowed class pointer or null.
    !unsafe { objc_getClass(NS_GLASS_EFFECT_VIEW.as_ptr()) }.is_null()
}

fn reduce_transparency() -> bool {
    // SAFETY: all strings are NUL-terminated C strings and selectors are valid;
    // `objc_msgSend` is cast to the exact pointer and BOOL signatures of the two
    // `NSWorkspace` methods, and the workspace singleton is checked for null.
    unsafe {
        let workspace_class = objc_getClass(NS_WORKSPACE.as_ptr());
        if workspace_class.is_null() {
            return false;
        }
        let send_ptr: PtrMessage = std::mem::transmute(objc_msgSend as *const ());
        let send_bool: BoolMessage = std::mem::transmute(objc_msgSend as *const ());
        let workspace = send_ptr(workspace_class, sel_registerName(SHARED_WORKSPACE.as_ptr()));
        if workspace.is_null() {
            return false;
        }
        send_bool(workspace, sel_registerName(REDUCE_TRANSPARENCY.as_ptr())) != 0
    }
}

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

pub(super) fn apply_dark(_shell: &crate::Shell, _dark: bool) {}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::{MacVisualEffectMaterial, SystemMaterial};

    use crate::shell::INITIAL_SIZE;
    use crate::shell::test_support::runtime;

    const FRAME_STEP: f64 = 1.0 / 60.0;
    const WINDOW_RECT: [f32; 4] = [0.0, 0.0, INITIAL_SIZE.0, INITIAL_SIZE.1];

    #[test]
    fn shell_material_switch_replaces_the_system_material_layer() {
        let mut runtime = runtime();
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
            Some((SystemMaterial::Popover, WINDOW_RECT))
        );
        assert_eq!(
            glass.first().map(|draw| draw.params().get_macos_material()),
            Some(Some(MacVisualEffectMaterial::UnderWindowBackground))
        );

        runtime.update(|shell, _| shell.settings.window_material = WindowMaterial::Glass);
        runtime.frame(FRAME_STEP);
        let glass_from_settings = runtime.system_materials();
        assert_eq!(
            glass_from_settings
                .first()
                .map(|draw| (draw.material, draw.rect)),
            Some((SystemMaterial::Popover, WINDOW_RECT))
        );

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Opaque, tx));
        runtime.frame(FRAME_STEP);
        assert_eq!(runtime.system_materials(), []);
    }
}
