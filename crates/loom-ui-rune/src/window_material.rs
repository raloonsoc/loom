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
