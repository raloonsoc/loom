use loom_update::{AppVersion, SelfUpdate};

pub(crate) fn self_update() -> Option<SelfUpdate> {
    if cfg!(debug_assertions) {
        tracing::debug!("update checks are off in debug builds");
        return None;
    }
    let current = match env!("CARGO_PKG_VERSION").parse::<AppVersion>() {
        Ok(current) => current,
        Err(error) => {
            tracing::warn!(%error, "update checks are off");
            return None;
        }
    };
    let executable = match std::env::current_exe() {
        Ok(executable) => executable,
        Err(error) => {
            tracing::warn!(%error, "update checks are off: the running executable is unknown");
            return None;
        }
    };
    match SelfUpdate::new(current, &executable) {
        Ok(updater) => Some(updater),
        Err(error) => {
            tracing::info!(%error, "update checks are off");
            None
        }
    }
}
