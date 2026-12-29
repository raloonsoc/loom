use std::env::VarError;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use loom_cache::DataScope;
use tracing::Subscriber;
use tracing_appender::non_blocking;
use tracing_appender::non_blocking::{NonBlocking, WorkerGuard};
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::{self, MakeWriter};

use crate::startup_error::StartupError;

const LOG_FILTER_ENV: &str = "LOOM_LOG";
const LOG_DIRECTORY: &str = "logs";
const LOG_FILE_PREFIX: &str = "loom";
const DEFAULT_LOG_FILTER: &str = "info";

pub(crate) fn start(scope: DataScope) -> Result<WorkerGuard, StartupError> {
    let filter = read_log_spec()
        .and_then(|log_spec| build_filter(log_spec.as_deref()))
        .map_err(StartupError::log_filter)?;
    install(scope, filter).map_err(StartupError::config_folder)
}

fn install(scope: DataScope, filter: EnvFilter) -> Result<WorkerGuard> {
    let config_directory =
        dirs::config_dir().context("the configuration directory is unavailable")?;
    let logs_directory = logs_directory_under(scope, &config_directory)?;
    let (writer, guard) = log_writer(&logs_directory)?;

    tracing::subscriber::set_global_default(subscriber(filter, writer))
        .context("failed to install the tracing subscriber")?;

    Ok(guard)
}

fn logs_directory_under(scope: DataScope, config_directory: &Path) -> Result<PathBuf> {
    let directory = config_directory
        .join(scope.folder_name())
        .join(LOG_DIRECTORY);
    fs::create_dir_all(&directory).context("failed to create the log directory")?;
    Ok(directory)
}

fn log_writer(logs_directory: &Path) -> Result<(NonBlocking, WorkerGuard)> {
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE_PREFIX)
        .build(logs_directory)
        .context("failed to create the log file")?;
    Ok(non_blocking(appender))
}

fn read_log_spec() -> Result<Option<String>> {
    match std::env::var(LOG_FILTER_ENV) {
        Ok(log_spec) => Ok(Some(log_spec)),
        Err(VarError::NotPresent) => Ok(None),
        Err(VarError::NotUnicode(_)) => bail!("{LOG_FILTER_ENV} is not valid Unicode"),
    }
}

fn build_filter(log_spec: Option<&str>) -> Result<EnvFilter> {
    let directive = log_spec.unwrap_or(DEFAULT_LOG_FILTER);
    EnvFilter::try_new(directive)
        .with_context(|| format!("invalid {LOG_FILTER_ENV} filter directive"))
}

fn subscriber<W>(filter: EnvFilter, writer: W) -> impl Subscriber + Send + Sync + 'static
where
    W: for<'writer> MakeWriter<'writer> + Send + Sync + 'static,
{
    fmt::Subscriber::builder()
        .with_ansi(false)
        .with_env_filter(filter)
        .with_writer(writer)
        .finish()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsStr;

    use loom_cache::CacheError;

    use super::*;
    use crate::test_support::temporary_directory;

    const DATE_SUFFIX_LENGTH: usize = "YYYY-MM-DD".len();
    const DEBUG_MESSAGE: &str = "debug message";
    const INFO_MESSAGE: &str = "info message";

    #[test]
    fn falls_back_to_info_when_log_spec_is_unset() -> Result<()> {
        let contents = capture_temporary_logs(None, write_both_levels)?;
        assert!(contents.contains(INFO_MESSAGE));
        assert!(!contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn honors_debug_when_log_spec_requests_debug() -> Result<()> {
        let contents = capture_temporary_logs(Some("debug"), write_both_levels)?;
        assert!(contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn writes_debug_lines_to_a_dated_file_in_the_logs_directory() -> Result<()> {
        let config_directory = temporary_directory()?;
        let logs_directory = logs_directory_under(DataScope::Installed, &config_directory)?;
        let contents = capture_logs(&logs_directory, Some("debug"), write_both_levels)?;
        fs::remove_dir_all(&config_directory)?;
        assert!(contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn creates_the_logs_directory_inside_the_config_folder() -> Result<()> {
        let config_directory = temporary_directory()?;
        for scope in [DataScope::Installed, DataScope::Development] {
            let logs_directory = logs_directory_under(scope, &config_directory)?;
            assert!(logs_directory.is_dir());
            assert!(logs_directory.ends_with(Path::new(scope.folder_name()).join(LOG_DIRECTORY)));
        }
        fs::remove_dir_all(&config_directory)?;
        Ok(())
    }

    #[test]
    fn a_startup_error_reaches_the_log_with_both_schema_versions() -> Result<()> {
        let error = StartupError::opening_data(
            anyhow::Error::from(CacheError::NewerSchema {
                found: 99,
                supported: 21,
            })
            .context("failed to open the library database"),
        );

        let contents = capture_temporary_logs(None, || error.log())?;

        assert!(contents.contains("ERROR"));
        assert!(contents.contains("99"));
        assert!(contents.contains("21"));
        Ok(())
    }

    #[test]
    fn rejects_a_log_spec_that_is_not_a_filter() {
        assert!(build_filter(Some("loom=not-a-level")).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn a_logs_directory_that_cannot_be_written_is_an_error() -> Result<()> {
        use std::os::unix::fs::PermissionsExt;

        let directory = temporary_directory()?;
        fs::create_dir_all(&directory)?;
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o500))?;

        let writer = log_writer(&directory);

        assert!(writer.is_err());
        fs::remove_dir_all(&directory)?;
        Ok(())
    }

    fn capture_temporary_logs(log_spec: Option<&str>, write: impl FnOnce()) -> Result<String> {
        let directory = temporary_directory()?;
        fs::create_dir_all(&directory)?;
        let contents = capture_logs(&directory, log_spec, write);
        fs::remove_dir_all(&directory)?;
        contents
    }

    fn capture_logs(
        directory: &Path,
        log_spec: Option<&str>,
        write: impl FnOnce(),
    ) -> Result<String> {
        let filter = build_filter(log_spec)?;
        let (writer, guard) = log_writer(directory)?;
        tracing::subscriber::with_default(subscriber(filter, writer), write);
        drop(guard);
        read_single_log_file(directory)
    }

    fn write_both_levels() {
        tracing::debug!(message = DEBUG_MESSAGE);
        tracing::info!(message = INFO_MESSAGE);
    }

    fn read_single_log_file(directory: &Path) -> Result<String> {
        let entries = fs::read_dir(directory)?.collect::<std::io::Result<Vec<_>>>()?;
        assert_eq!(entries.len(), 1, "expected exactly one log file");
        let path = entries[0].path();
        let file_name = path
            .file_name()
            .and_then(OsStr::to_str)
            .context("the log file name is not valid UTF-8")?;
        assert!(
            file_name.starts_with(LOG_FILE_PREFIX),
            "the log file name must use the configured prefix"
        );
        assert_eq!(
            file_name.len(),
            LOG_FILE_PREFIX.len() + 1 + DATE_SUFFIX_LENGTH,
            "the log file name must end with a date"
        );
        Ok(fs::read_to_string(path)?)
    }
}
