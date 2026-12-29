use crate::data_scope::DataScope;

#[cfg(target_os = "macos")]
mod security_tool_backend;

#[cfg(target_os = "macos")]
pub(super) use security_tool_backend::SecurityToolBackend;

#[cfg(target_os = "macos")]
pub(super) fn backend(scope: DataScope) -> SecurityToolBackend {
    SecurityToolBackend::system(scope)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn backend(scope: DataScope) -> super::keyring_backend::KeyringBackend {
    super::keyring_backend::KeyringBackend::new(super::keyring_backend::service(scope))
}
