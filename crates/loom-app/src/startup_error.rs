use loom_cache::CacheError;
use loom_ui::StartupFailure;

pub(crate) struct StartupError {
    pub(crate) failure: StartupFailure,
    pub(crate) cause: anyhow::Error,
}

impl StartupError {
    pub(crate) fn opening_data(cause: anyhow::Error) -> Self {
        let failure = match cause.downcast_ref::<CacheError>() {
            Some(CacheError::NewerSchema { .. }) => StartupFailure::NewerData,
            _ => StartupFailure::DataUnavailable,
        };
        Self { failure, cause }
    }

    pub(crate) fn config_folder(cause: anyhow::Error) -> Self {
        Self {
            failure: StartupFailure::ConfigFolderUnavailable,
            cause,
        }
    }

    pub(crate) fn log_filter(cause: anyhow::Error) -> Self {
        Self {
            failure: StartupFailure::InvalidLogFilter,
            cause,
        }
    }

    pub(crate) fn log(&self) {
        tracing::error!(error = format!("{:#}", self.cause), "Loom could not start");
    }
}
