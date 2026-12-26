#[cfg_attr(target_os = "macos", path = "window_material/macos.rs")]
#[cfg_attr(target_os = "windows", path = "window_material/windows.rs")]
#[cfg_attr(
    not(any(target_os = "macos", target_os = "windows")),
    path = "window_material/linux.rs"
)]
mod platform;

use loom_domain::WindowMaterial;
use rune::{El, Tx, WindowBackdrop};

pub(super) const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    platform::backdrop(material)
}

pub(super) const fn transparent(material: WindowMaterial) -> bool {
    platform::transparent(material)
}

pub(super) fn layer(material: WindowMaterial) -> Option<El> {
    platform::layer(material)
}

pub(super) fn apply(material: WindowMaterial, tx: &mut Tx) {
    platform::apply(material, tx);
}
