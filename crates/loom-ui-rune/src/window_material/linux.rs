use std::env;

use loom_domain::WindowMaterial;
use rune::{El, Tx, WindowBackdrop};

use super::SystemMaterials;

pub(super) const OFFERED: &[WindowMaterial] = &[WindowMaterial::Opaque, WindowMaterial::Blurred];

const WAYLAND_DISPLAY: &str = "WAYLAND_DISPLAY";
const CURRENT_DESKTOP: &str = "XDG_CURRENT_DESKTOP";
const DESKTOP_SEPARATOR: char = ':';
const BLURRING_DESKTOPS: &[&str] = &["KDE"];

pub(super) fn apply_dark(_shell: &crate::Shell, _dark: bool) {}

pub(super) fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: true,
        blur: compositor_blurs(),
        native: None,
    }
}

fn compositor_blurs() -> bool {
    let wayland = env::var_os(WAYLAND_DISPLAY).is_some();
    let desktop = env::var(CURRENT_DESKTOP).unwrap_or_default();
    let blurs = wayland && desktop_blurs(&desktop);
    tracing::debug!(wayland, blurs, "window blur support");
    blurs
}

fn desktop_blurs(desktop: &str) -> bool {
    desktop.split(DESKTOP_SEPARATOR).any(|name| {
        BLURRING_DESKTOPS
            .iter()
            .any(|known| name.eq_ignore_ascii_case(known))
    })
}

pub(super) const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    match material {
        WindowMaterial::Opaque => WindowBackdrop::None,
        WindowMaterial::Blurred | WindowMaterial::Glass => WindowBackdrop::Blur,
    }
}

pub(super) const fn transparent(material: WindowMaterial) -> bool {
    backdrop(material).is_active()
}

pub(super) fn layer(_: WindowMaterial) -> Option<El> {
    None
}

pub(super) fn apply(material: WindowMaterial, tx: &mut Tx) {
    let backdrop = backdrop(material);
    if backdrop.is_active() {
        tx.set_window_backdrop(backdrop);
    } else {
        tx.set_window_backdrop(WindowBackdrop::None);
        tx.set_window_transparent(false);
    }
}

#[cfg(test)]
mod tests {
    use loom_domain::WindowMaterial;
    use rune::WindowBackdrop;

    use super::{backdrop, transparent};

    #[test]
    fn glass_shares_the_blurred_backdrop() {
        assert_eq!(backdrop(WindowMaterial::Opaque), WindowBackdrop::None);
        assert_eq!(backdrop(WindowMaterial::Blurred), WindowBackdrop::Blur);
        assert_eq!(backdrop(WindowMaterial::Glass), WindowBackdrop::Blur);
    }

    #[test]
    fn translucent_materials_open_transparent_windows() {
        assert!(!transparent(WindowMaterial::Opaque));
        assert!(transparent(WindowMaterial::Blurred));
        assert!(transparent(WindowMaterial::Glass));
    }

    #[test]
    fn only_a_compositor_that_blurs_keeps_the_blur() {
        assert!(super::desktop_blurs("KDE"));
        assert!(super::desktop_blurs("ubuntu:KDE"));
        assert!(!super::desktop_blurs("GNOME"));
        assert!(!super::desktop_blurs(""));
    }
}
