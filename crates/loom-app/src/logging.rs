use std::env::VarError;
use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use tracing::Subscriber;
use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::{non_blocking, rolling};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::{self, MakeWriter};

const LOG_FILTER_ENV: &str = "LOOM_LOG";
pub(crate) const APP_DIRECTORY: &str = "loom";
const LOG_DIRECTORY: &str = "logs";
const LOG_FILE_PREFIX: &str = "loom";
const DEFAULT_LOG_FILTER: &str = "info";

pub(crate) fn logs_directory() -> Result<PathBuf> {
    let config_directory =
        dirs::config_dir().context("the configuration directory is unavailable")?;
    logs_directory_under(&config_directory)
}

pub(crate) fn init(logs_directory: &Path) -> Result<WorkerGuard> {
    let log_spec = read_log_spec()?;
    let filter = build_filter(log_spec.as_deref())?;
    let (writer, guard) = non_blocking(rolling::daily(logs_directory, LOG_FILE_PREFIX));

    tracing::subscriber::set_global_default(subscriber(filter, writer))
        .context("failed to install the tracing subscriber")?;

    Ok(guard)
}

fn logs_directory_under(config_directory: &Path) -> Result<PathBuf> {
    let directory = config_directory.join(APP_DIRECTORY).join(LOG_DIRECTORY);
    fs::create_dir_all(&directory).context("failed to create the log directory")?;
    Ok(directory)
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
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    use super::*;

    const TEST_DIRECTORY_PREFIX: &str = "loom-logging-test";
    const DATE_SUFFIX_LENGTH: usize = "YYYY-MM-DD".len();
    const DEBUG_MESSAGE: &str = "debug message";
    const INFO_MESSAGE: &str = "info message";

    #[test]
    fn falls_back_to_info_when_log_spec_is_unset() -> Result<()> {
        let contents = capture_temporary_logs(None)?;
        assert!(contents.contains(INFO_MESSAGE));
        assert!(!contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn honors_debug_when_log_spec_requests_debug() -> Result<()> {
        let contents = capture_temporary_logs(Some("debug"))?;
        assert!(contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn writes_debug_lines_to_a_dated_file_in_the_logs_directory() -> Result<()> {
        let config_directory = temporary_directory()?;
        let logs_directory = logs_directory_under(&config_directory)?;
        let contents = capture_logs(&logs_directory, Some("debug"))?;
        fs::remove_dir_all(&config_directory)?;
        assert!(contents.contains(DEBUG_MESSAGE));
        Ok(())
    }

    #[test]
    fn creates_the_logs_directory_inside_the_config_folder() -> Result<()> {
        let config_directory = temporary_directory()?;
        let logs_directory = logs_directory_under(&config_directory)?;
        assert!(logs_directory.is_dir());
        assert!(logs_directory.ends_with(Path::new(APP_DIRECTORY).join(LOG_DIRECTORY)));
        fs::remove_dir_all(&config_directory)?;
        Ok(())
    }

    fn capture_temporary_logs(log_spec: Option<&str>) -> Result<String> {
        let directory = temporary_directory()?;
        fs::create_dir_all(&directory)?;
        let contents = capture_logs(&directory, log_spec);
        fs::remove_dir_all(&directory)?;
        contents
    }

    fn capture_logs(directory: &Path, log_spec: Option<&str>) -> Result<String> {
        let filter = build_filter(log_spec)?;
        let (writer, guard) = non_blocking(rolling::daily(directory, LOG_FILE_PREFIX));
        tracing::subscriber::with_default(subscriber(filter, writer), || {
            tracing::debug!(message = DEBUG_MESSAGE);
            tracing::info!(message = INFO_MESSAGE);
        });
        drop(guard);
        read_single_log_file(directory)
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

    fn temporary_directory() -> Result<PathBuf> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let timestamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
        Ok(std::env::temp_dir().join(format!(
            "{TEST_DIRECTORY_PREFIX}-{}-{timestamp}-{sequence}",
            std::process::id()
        )))
    }
}
