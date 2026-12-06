#[cfg_attr(target_os = "macos", path = "window_material/macos.rs")]
#[cfg_attr(windows, path = "window_material/windows.rs")]
#[cfg_attr(
    not(any(target_os = "macos", windows)),
    path = "window_material/linux.rs"
)]
mod platform;

use gpui_kit::{Window, WindowBackgroundAppearance};
use loom_domain::WindowMaterial;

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

pub(crate) fn window_background(
    material: WindowMaterial,
    dark: bool,
) -> WindowBackgroundAppearance {
    background_for(usable_material(material), dark)
}

pub(crate) fn apply_material(window: &mut Window, material: WindowMaterial, dark: bool) {
    let usable = usable_material(material);
    platform::apply(window, background_for(usable, dark), dark);
}

#[cfg(not(test))]
fn system() -> SystemMaterials {
    use std::sync::OnceLock;

    static SYSTEM: OnceLock<SystemMaterials> = OnceLock::new();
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
        WindowMaterial::Mica | WindowMaterial::Glass if is_native(material, system.native) => {
            material
        }
        _ if !system.blur => WindowMaterial::Opaque,
        _ => WindowMaterial::Blurred,
    }
}

const fn is_native(material: WindowMaterial, native: Option<WindowMaterial>) -> bool {
    matches!(
        (material, native),
        (WindowMaterial::Mica, Some(WindowMaterial::Mica))
            | (WindowMaterial::Glass, Some(WindowMaterial::Glass))
    )
}

const fn background_for(usable: WindowMaterial, dark: bool) -> WindowBackgroundAppearance {
    match usable {
        WindowMaterial::Opaque => WindowBackgroundAppearance::Opaque,
        WindowMaterial::Blurred => WindowBackgroundAppearance::Blurred,
        WindowMaterial::Mica if dark => WindowBackgroundAppearance::MicaAltBackdrop,
        WindowMaterial::Mica => WindowBackgroundAppearance::MicaBackdrop,
        WindowMaterial::Glass => WindowBackgroundAppearance::Transparent,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOWS_11: SystemMaterials = SystemMaterials {
        transparency: true,
        blur: true,
        native: Some(WindowMaterial::Mica),
    };
    const MACOS_26: SystemMaterials = SystemMaterials {
        native: Some(WindowMaterial::Glass),
        ..WINDOWS_11
    };

    #[test]
    fn a_material_the_system_lacks_falls_back_to_blur_or_to_opaque() {
        let bare = SystemMaterials {
            native: None,
            ..WINDOWS_11
        };
        let solid = SystemMaterials {
            transparency: false,
            ..WINDOWS_11
        };
        let unblurred = SystemMaterials {
            blur: false,
            ..bare
        };

        assert_eq!(
            material_on(WindowMaterial::Mica, WINDOWS_11),
            WindowMaterial::Mica
        );
        assert_eq!(
            material_on(WindowMaterial::Glass, MACOS_26),
            WindowMaterial::Glass
        );
        assert_eq!(
            material_on(WindowMaterial::Glass, WINDOWS_11),
            WindowMaterial::Blurred
        );
        assert_eq!(
            material_on(WindowMaterial::Mica, MACOS_26),
            WindowMaterial::Blurred
        );
        assert_eq!(
            material_on(WindowMaterial::Mica, bare),
            WindowMaterial::Blurred
        );
        assert_eq!(
            material_on(WindowMaterial::Blurred, solid),
            WindowMaterial::Opaque
        );
        assert_eq!(
            material_on(WindowMaterial::Mica, unblurred),
            WindowMaterial::Opaque
        );
        assert_eq!(
            material_on(WindowMaterial::Opaque, WINDOWS_11),
            WindowMaterial::Opaque
        );
    }

    #[test]
    fn mica_follows_the_appearance() {
        assert_eq!(
            background_for(WindowMaterial::Mica, true),
            WindowBackgroundAppearance::MicaAltBackdrop
        );
        assert_eq!(
            background_for(WindowMaterial::Mica, false),
            WindowBackgroundAppearance::MicaBackdrop
        );
        assert_eq!(
            background_for(WindowMaterial::Glass, true),
            WindowBackgroundAppearance::Transparent
        );
    }

    #[test]
    fn the_system_only_reports_a_native_material_its_platform_offers() {
        let native = platform::system().native;

        assert!(native.is_none_or(|material| {
            matches!(material, WindowMaterial::Mica | WindowMaterial::Glass)
                && offered_materials().contains(&material)
        }));
    }

    #[test]
    fn each_platform_offers_its_own_materials() {
        let offered = offered_materials();

        assert!(offered.contains(&WindowMaterial::Opaque));
        assert!(offered.contains(&WindowMaterial::Blurred));
        assert_eq!(offered.contains(&WindowMaterial::Mica), cfg!(windows));
        assert_eq!(
            offered.contains(&WindowMaterial::Glass),
            cfg!(target_os = "macos")
        );
    }
}
