use std::ffi::c_void;
use std::ptr;
use std::sync::OnceLock;

use gpui_kit::{Window, WindowBackgroundAppearance};
use loom_domain::WindowMaterial;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

use super::SystemMaterials;

pub(super) const OFFERED: &[WindowMaterial] = &[
    WindowMaterial::Opaque,
    WindowMaterial::Blurred,
    WindowMaterial::Mica,
];

type Hwnd = *mut c_void;
type Hkey = isize;
type Bool = i32;

const DWMWA_USE_IMMERSIVE_DARK_MODE: u32 = 20;
const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
const DWMSBT_NONE: u32 = 1;
const DWMSBT_MAINWINDOW: u32 = 2;
const DWMSBT_TRANSIENTWINDOW: u32 = 3;
const DWMSBT_TABBEDWINDOW: u32 = 4;
const FIRST_MICA_BUILD: u32 = 22_000;
const FIRST_SYSTEM_BACKDROP_BUILD: u32 = 22_621;
const SUCCESS: i32 = 0;
const HKEY_CURRENT_USER: Hkey = 0x8000_0001_u32.cast_signed() as Hkey;
const RRF_RT_REG_DWORD: u32 = 0x0000_0010;
const PERSONALIZE_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const TRANSPARENCY_VALUE: &str = "EnableTransparency";
const CSD_VERSION_LEN: usize = 128;

#[repr(C)]
struct OsVersionInfo {
    size: u32,
    major: u32,
    minor: u32,
    build: u32,
    platform: u32,
    csd_version: [u16; CSD_VERSION_LEN],
}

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

#[link(name = "ntdll")]
unsafe extern "system" {
    fn RtlGetVersion(info: *mut OsVersionInfo) -> i32;
}

pub(super) fn system() -> SystemMaterials {
    SystemMaterials {
        transparency: transparency_enabled(),
        blur: true,
        native: (windows_build() >= FIRST_MICA_BUILD).then_some(WindowMaterial::Mica),
    }
}

pub(super) fn apply(window: &mut Window, wanted: WindowBackgroundAppearance, dark: bool) {
    let hwnd = window_handle(window);
    if let Some(hwnd) = hwnd {
        set_attribute(hwnd, DWMWA_USE_IMMERSIVE_DARK_MODE, &Bool::from(dark));
    }
    window.set_background_appearance(WindowBackgroundAppearance::Opaque);
    let Some(hwnd) = hwnd.filter(|_| windows_build() >= FIRST_SYSTEM_BACKDROP_BUILD) else {
        window.set_background_appearance(wanted);
        return;
    };
    match wanted {
        WindowBackgroundAppearance::Opaque => {}
        WindowBackgroundAppearance::Transparent => {
            window.set_background_appearance(WindowBackgroundAppearance::Transparent);
        }
        WindowBackgroundAppearance::Blurred
        | WindowBackgroundAppearance::MicaBackdrop
        | WindowBackgroundAppearance::MicaAltBackdrop => {
            window.set_background_appearance(WindowBackgroundAppearance::MicaBackdrop);
        }
    }
    set_attribute(hwnd, DWMWA_SYSTEMBACKDROP_TYPE, &backdrop_type(wanted));
}

const fn backdrop_type(wanted: WindowBackgroundAppearance) -> u32 {
    match wanted {
        WindowBackgroundAppearance::Blurred => DWMSBT_TRANSIENTWINDOW,
        WindowBackgroundAppearance::MicaBackdrop => DWMSBT_MAINWINDOW,
        WindowBackgroundAppearance::MicaAltBackdrop => DWMSBT_TABBEDWINDOW,
        WindowBackgroundAppearance::Opaque | WindowBackgroundAppearance::Transparent => DWMSBT_NONE,
    }
}

fn window_handle(window: &Window) -> Option<Hwnd> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(window).ok()?.as_raw()
    else {
        return None;
    };
    Some(handle.hwnd.get() as Hwnd)
}

fn set_attribute<T>(hwnd: Hwnd, attribute: u32, value: &T) {
    let size = u32::try_from(size_of::<T>()).unwrap_or(u32::MAX);
    // SAFETY: `hwnd` is the live window GPUI handed out through
    // `raw-window-handle`, and `value` is a plain value whose size is passed
    // alongside it, as `DwmSetWindowAttribute` requires.
    let status =
        unsafe { DwmSetWindowAttribute(hwnd, attribute, ptr::from_ref(value).cast(), size) };
    if status != SUCCESS {
        tracing::debug!(attribute, status, "the window attribute was not applied");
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

fn windows_build() -> u32 {
    static BUILD: OnceLock<u32> = OnceLock::new();
    *BUILD.get_or_init(|| {
        let mut info = OsVersionInfo {
            size: u32::try_from(size_of::<OsVersionInfo>()).unwrap_or(u32::MAX),
            major: 0,
            minor: 0,
            build: 0,
            platform: 0,
            csd_version: [0; CSD_VERSION_LEN],
        };
        // SAFETY: `info` is an `OSVERSIONINFOW` with its size set, as
        // `RtlGetVersion` requires.
        let status = unsafe { RtlGetVersion(&raw mut info) };
        if status == SUCCESS { info.build } else { 0 }
    })
}
