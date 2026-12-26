use loom_domain::WindowMaterial;
use rune::{El, Tx, WindowBackdrop};

pub(super) const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    match material {
        WindowMaterial::Opaque => WindowBackdrop::None,
        WindowMaterial::Blurred | WindowMaterial::Glass => WindowBackdrop::Acrylic,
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
        assert_eq!(backdrop(WindowMaterial::Blurred), WindowBackdrop::Acrylic);
        assert_eq!(backdrop(WindowMaterial::Glass), WindowBackdrop::Acrylic);
    }

    #[test]
    fn translucent_materials_open_transparent_windows() {
        assert!(!transparent(WindowMaterial::Opaque));
        assert!(transparent(WindowMaterial::Blurred));
        assert!(transparent(WindowMaterial::Glass));
    }
}
