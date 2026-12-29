#[cfg_attr(target_os = "macos", path = "window_material/macos.rs")]
#[cfg_attr(target_os = "windows", path = "window_material/windows.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    path = "window_material/linux.rs"
)]
mod platform;

use loom_domain::WindowMaterial;
use rune::{El, Tx, WindowBackdrop, el};

use crate::Rgba;

pub(super) const WINDOW_TINT_KEY: &str = "window-tint";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SystemMaterials {
    transparency: bool,
    blur: bool,
    native: Option<WindowMaterial>,
}

pub(crate) const fn offered_materials() -> &'static [WindowMaterial] {
    platform::OFFERED
}

pub(crate) fn usable_material(material: WindowMaterial) -> WindowMaterial {
    material_on(material, system())
}

#[cfg(not(test))]
fn system() -> SystemMaterials {
    static SYSTEM: std::sync::OnceLock<SystemMaterials> = std::sync::OnceLock::new();
    *SYSTEM.get_or_init(platform::system)
}

#[cfg(test)]
const fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: true,
        blur: true,
        native: None,
    }
}

const fn material_on(material: WindowMaterial, system: SystemMaterials) -> WindowMaterial {
    match material {
        WindowMaterial::Opaque => WindowMaterial::Opaque,
        _ if !system.transparency => WindowMaterial::Opaque,
        WindowMaterial::Glass if matches!(system.native, Some(WindowMaterial::Glass)) => {
            WindowMaterial::Glass
        }
        _ if !system.blur => WindowMaterial::Opaque,
        _ => WindowMaterial::Blurred,
    }
}

pub(super) const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    platform::backdrop(material)
}

pub(super) const fn transparent(material: WindowMaterial) -> bool {
    platform::transparent(material)
}

pub(super) fn layer(material: WindowMaterial) -> Option<El> {
    platform::layer(material)
}

pub(super) fn tint(material: WindowMaterial, color: Rgba) -> Option<El> {
    material.is_translucent().then(|| {
        el().key(WINDOW_TINT_KEY)
            .absolute(0.0, 0.0)
            .w_full()
            .h_full()
            .fill(color.into())
    })
}

pub(super) fn apply(material: WindowMaterial, tx: &mut Tx) {
    platform::apply(material, tx);
}

pub(super) fn apply_dark(shell: &crate::Shell, dark: bool) {
    platform::apply_dark(shell, dark);
}

#[cfg(any(target_os = "windows", test))]
pub(super) struct DarkMemo {
    last: std::sync::Mutex<Option<(isize, bool)>>,
}

#[cfg(any(target_os = "windows", test))]
impl DarkMemo {
    pub(super) const fn new() -> Self {
        Self {
            last: std::sync::Mutex::new(None),
        }
    }

    pub(super) fn claim(&self, hwnd: isize, dark: bool) -> bool {
        let mut last = self
            .last
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if *last == Some((hwnd, dark)) {
            return false;
        }
        *last = Some((hwnd, dark));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS_11: SystemMaterials = SystemMaterials {
        transparency: true,
        blur: true,
        native: None,
    };
    const MACOS_26: SystemMaterials = SystemMaterials {
        native: Some(WindowMaterial::Glass),
        ..WINDOWS_11
    };

    #[test]
    fn a_material_the_system_lacks_falls_back_to_blur_or_to_opaque() {
        let solid = SystemMaterials {
            transparency: false,
            ..WINDOWS_11
        };
        let unblurred = SystemMaterials {
            blur: false,
            ..WINDOWS_11
        };

        assert_eq!(
            material_on(WindowMaterial::Glass, MACOS_26),
            WindowMaterial::Glass
        );
        assert_eq!(
            material_on(WindowMaterial::Glass, WINDOWS_11),
            WindowMaterial::Blurred
        );
        assert_eq!(
            material_on(WindowMaterial::Blurred, solid),
            WindowMaterial::Opaque
        );
        assert_eq!(
            material_on(WindowMaterial::Glass, unblurred),
            WindowMaterial::Opaque
        );
        assert_eq!(
            material_on(WindowMaterial::Opaque, WINDOWS_11),
            WindowMaterial::Opaque
        );
    }

    #[test]
    fn the_shell_palette_and_window_use_the_usable_material() {
        let mut runtime = crate::shell::test_support::runtime();
        runtime.update(|shell, _| {
            shell.settings.window_material = WindowMaterial::Blurred;
        });
        runtime.frame(0.0);
        let blurred = runtime
            .state
            .active_theme(true, crate::ContrastLevel::Standard);
        assert!(blurred.palette.page_background.a < 1.0);

        runtime.update(|shell, tx| shell.set_material(WindowMaterial::Opaque, tx));
        runtime.frame(0.0);
        let opaque = runtime
            .state
            .active_theme(true, crate::ContrastLevel::Standard);
        assert!((opaque.palette.page_background.a - 1.0).abs() < f32::EPSILON);
        assert_eq!(
            usable_material(WindowMaterial::Glass),
            WindowMaterial::Blurred
        );
    }

    #[test]
    fn the_glass_setting_mounts_the_usable_layer_and_tint() {
        let mut runtime = crate::shell::test_support::runtime();
        runtime.update(|shell, _| {
            shell.settings.window_material = WindowMaterial::Glass;
        });
        runtime.frame(0.0);

        assert_ne!(
            usable_material(WindowMaterial::Glass),
            WindowMaterial::Glass
        );
        assert!(
            runtime
                .elements()
                .iter()
                .any(|element| { element.key.as_deref() == Some(WINDOW_TINT_KEY) })
        );

        runtime.update(|shell, _| {
            shell.settings.window_material = WindowMaterial::Opaque;
        });
        runtime.frame(0.0);
        crate::shell::test_support::settle(&mut runtime);
        assert!(
            runtime
                .elements()
                .iter()
                .all(|element| { element.key.as_deref() != Some(WINDOW_TINT_KEY) })
        );
    }

    #[test]
    fn the_system_only_reports_a_native_material_its_platform_offers() {
        let native = platform::system().native;

        assert!(native.is_none_or(|material| {
            material == WindowMaterial::Glass && offered_materials().contains(&material)
        }));
    }

    #[test]
    fn each_platform_offers_its_own_materials() {
        let offered = offered_materials();

        assert!(offered.contains(&WindowMaterial::Opaque));
        assert!(offered.contains(&WindowMaterial::Blurred));
        assert_eq!(
            offered.contains(&WindowMaterial::Glass),
            cfg!(target_os = "macos")
        );
    }

    #[test]
    fn dark_is_applied_only_when_the_window_or_dark_mode_changes() {
        let memo = super::DarkMemo::new();

        assert!(memo.claim(10, false));
        assert!(!memo.claim(10, false));
        assert!(memo.claim(10, true));
        assert!(!memo.claim(10, true));
        assert!(memo.claim(11, true));
        assert!(!memo.claim(11, true));
        assert!(memo.claim(11, false));
    }
}
