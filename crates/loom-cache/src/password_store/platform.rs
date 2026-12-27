#[cfg(target_os = "macos")]
mod security_tool_backend;

#[cfg(target_os = "macos")]
pub(super) use security_tool_backend::SecurityToolBackend;

#[cfg(target_os = "macos")]
pub(super) fn backend() -> SecurityToolBackend {
    SecurityToolBackend::system()
}

#[cfg(not(target_os = "macos"))]
pub(super) fn backend() -> super::keyring_backend::KeyringBackend {
    super::keyring_backend::KeyringBackend::new(super::keyring_backend::SERVICE)
}
