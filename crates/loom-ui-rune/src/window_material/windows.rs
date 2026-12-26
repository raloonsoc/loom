use std::ffi::c_void;
use std::ptr;

use loom_domain::WindowMaterial;
use rune::raw_window_handle::RawWindowHandle;
use rune::{El, Tx, WindowBackdrop};

use super::{DarkMemo, SystemMaterials};

pub(super) const OFFERED: &[WindowMaterial] = &[WindowMaterial::Opaque, WindowMaterial::Blurred];

type Hkey = isize;
type Hwnd = *mut c_void;

const SUCCESS: i32 = 0;
const HKEY_CURRENT_USER: Hkey = 0x8000_0001_u32.cast_signed() as Hkey;
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TRANSPARENCY_VALUE: &str = "EnableTransparency";
const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;

#[link(name = "dwmapi")]
unsafe extern "system" {
    fn DwmSetWindowAttribute(hwnd: Hwnd, attribute: u32, value: *const c_void, size: u32) -> i32;
}

#[link(name = "advapi32")]
unsafe extern "system" {
    fn RegGetValueW(
        key: Hkey,
        sub_key: *const u16,
        value: *const u16,
        flags: u32,
        kind: *mut u32,
        data: *mut c_void,
        data_size: *mut u32,
    ) -> i32;
}

pub(super) fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: transparency_enabled(),
        blur: true,
        native: None,
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

fn transparency_enabled() -> bool {
    let key = wide(PERSONALIZE_KEY);
    let value = wide(TRANSPARENCY_VALUE);
    let mut enabled: u32 = 1;
    let mut size = u32::try_from(size_of::<u32>()).unwrap_or(u32::MAX);
    // SAFETY: `key` and `value` are NUL-terminated UTF-16 strings that outlive
    // the call, and `enabled` is a DWORD buffer whose size is in `size`.
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_DWORD,
            ptr::null_mut(),
            ptr::from_mut(&mut enabled).cast(),
            &raw mut size,
        )
    };
    status != SUCCESS || enabled != 0
}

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

pub(super) fn apply_dark(shell: &crate::Shell, dark: bool) {
    static LAST_DARK: DarkMemo = DarkMemo::new();

    shell
        .with_native_window(|handle| {
            if let RawWindowHandle::Win32(win32) = handle.as_raw() {
                let hwnd = win32.hwnd.get();
                if LAST_DARK.claim(hwnd, dark) {
                    set_immersive_dark(hwnd as Hwnd, dark);
                }
            }
        })
        .unwrap_or(());
}

fn set_immersive_dark(hwnd: Hwnd, dark: bool) {
    let enabled: i32 = i32::from(dark);
    let size = u32::try_from(size_of::<i32>()).unwrap_or(u32::MAX);
    // SAFETY: `hwnd` is the live window handle Rune handed out through
    // `raw-window-handle`, and `enabled` is a `BOOL` value of size `size`.
    let status = unsafe {
        DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            ptr::from_ref(&enabled).cast(),
            size,
        )
    };
    if status != SUCCESS {
        tracing::debug!(status, "the dark mode attribute was not applied");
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
