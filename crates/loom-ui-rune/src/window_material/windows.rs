use loom_domain::WindowMaterial;
use rune::{El, WindowBackdrop};

pub(super) const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    match material {
        WindowMaterial::Blurred => WindowBackdrop::Acrylic,
        WindowMaterial::Opaque | WindowMaterial::Glass => WindowBackdrop::None,
    }
}

pub(super) fn layer(_: WindowMaterial) -> Option<El> {
    None
}
