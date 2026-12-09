#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(
    target_os = "macos",
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "windows", target_arch = "x86_64")
)))]
mod unsupported;
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
mod windows;

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(crate) use linux::{ASSET_NAME, install, installed_copy, relaunch, staging_directory};
#[cfg(target_os = "macos")]
pub(crate) use macos::{ASSET_NAME, install, installed_copy, relaunch, staging_directory};
#[cfg(not(any(
    target_os = "macos",
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "windows", target_arch = "x86_64")
)))]
pub(crate) use unsupported::{ASSET_NAME, install, installed_copy, relaunch, staging_directory};
#[cfg(all(target_os = "windows", target_arch = "x86_64"))]
pub(crate) use windows::{ASSET_NAME, install, installed_copy, relaunch, staging_directory};
