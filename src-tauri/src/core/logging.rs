//! Rotating, UTF-8 file logging built on `tracing` + `tracing-appender`.

use std::path::Path;

use tracing_appender::non_blocking::WorkerGuard;
use tracing_appender::rolling::{RollingFileAppender, Rotation};
use tracing_subscriber::EnvFilter;

use crate::core::models::CoreError;

/// File name prefix for daily log files (`wintune-studio.log.YYYY-MM-DD`).
pub const LOG_FILE_PREFIX: &str = "wintune-studio.log";

/// Keeps the non-blocking log worker alive. Dropping it flushes pending log lines.
#[derive(Debug)]
#[must_use = "dropping the LogGuard immediately stops the background log writer"]
pub struct LogGuard {
    _guard: WorkerGuard,
    global: bool,
}

impl LogGuard {
    /// `true` if this call installed the process-wide subscriber.
    /// `false` if another subscriber was already installed (for example, by an earlier test).
    pub fn is_global_subscriber(&self) -> bool {
        self.global
    }
}

/// Sets up a log file in `logs_dir` that rotates daily and is written as UTF-8.
///
/// Calling this more than once is safe. If a global subscriber already exists,
/// the function still returns `Ok(LogGuard)` with `is_global_subscriber() == false`.
pub fn init_logging(logs_dir: &Path, level: &str) -> Result<LogGuard, CoreError> {
    std::fs::create_dir_all(logs_dir).map_err(CoreError::Io)?;

    // Same as `tracing_appender::rolling::daily(logs_dir, LOG_FILE_PREFIX)`,
    // but returns an error instead of panicking when the file can't be created.
    let appender = RollingFileAppender::builder()
        .rotation(Rotation::DAILY)
        .filename_prefix(LOG_FILE_PREFIX)
        .build(logs_dir)
        .map_err(|e| CoreError::Logging(format!("cannot create rolling log file: {e}")))?;

    let (non_blocking, guard) = tracing_appender::non_blocking(appender);

    let filter = EnvFilter::try_new(level)
        .or_else(|_| EnvFilter::try_new("info"))
        .map_err(|e| CoreError::Logging(format!("invalid log filter '{level}': {e}")))?;

    let global = tracing_subscriber::fmt()
        .with_writer(non_blocking)
        .with_ansi(false)
        .with_target(true)
        .with_env_filter(filter)
        .try_init()
        .is_ok();

    if global {
        tracing::info!(logs_dir = %logs_dir.display(), "logging initialized");
    }

    Ok(LogGuard {
        _guard: guard,
        global,
    })
}
