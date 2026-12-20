//! Shared domain models and the unified error type.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Risk level attached to every action or tweak.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum RiskLevel {
    #[default]
    Safe,
    Moderate,
    Advanced,
}

impl RiskLevel {
    /// `Moderate` and `Advanced` require a snapshot/backup before running.
    pub fn requires_backup(self) -> bool {
        !matches!(self, RiskLevel::Safe)
    }
}

/// The functional modules of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ModuleId {
    Dashboard,
    Memory,
    StartupServices,
    Cleaner,
    Tweaks,
    Safety,
    Bloatware,
    Hardware,
}

/// Action type recorded in the audit ledger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ActionType {
    RegistrySet,
    RegistryDelete,
    ServiceStartType,
    StartupToggle,
    PowerPlan,
    FileDelete,
    MemoryTrim,
    RestorePoint,
    ScheduledTaskToggle,
    AppxRemove,
    HardwareControl,
}

/// Summary of one operation (scan, clean, batch tweak, ...).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OperationSummary {
    pub operation_id: Uuid,
    pub module: ModuleId,
    pub title: String,
    pub started_at: DateTime<Utc>,
    pub finished_at: Option<DateTime<Utc>>,
    pub succeeded: u32,
    pub failed: u32,
    pub skipped: u32,
    pub cancelled: bool,
    pub messages: Vec<String>,
}

impl OperationSummary {
    pub fn new(module: ModuleId, title: impl Into<String>) -> Self {
        Self {
            operation_id: Uuid::new_v4(),
            module,
            title: title.into(),
            started_at: Utc::now(),
            finished_at: None,
            succeeded: 0,
            failed: 0,
            skipped: 0,
            cancelled: false,
            messages: Vec::new(),
        }
    }

    /// Marks the operation as finished at the current time.
    pub fn finish(&mut self) {
        self.finished_at = Some(Utc::now());
    }

    /// Succeeded only when nothing failed and it was not cancelled.
    pub fn is_success(&self) -> bool {
        self.failed == 0 && !self.cancelled
    }
}

/// Unified error type for the whole `wintune_core` crate.
#[derive(Debug, thiserror::Error)]
pub enum CoreError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("operation cancelled")]
    Cancelled,

    #[error("permission denied: {0}")]
    PermissionDenied(String),

    #[error("validation error: {0}")]
    Validation(String),

    #[error("Win32 API `{api}` failed (code {code}): {message}")]
    Win32 {
        api: String,
        code: u32,
        message: String,
    },

    #[error("logging error: {0}")]
    Logging(String),

    #[error("protected target: {0}")]
    ProtectedTarget(String),

    #[error("system error: {0}")]
    System(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn risk_backup_rule() {
        assert!(!RiskLevel::Safe.requires_backup());
        assert!(RiskLevel::Moderate.requires_backup());
        assert!(RiskLevel::Advanced.requires_backup());
    }

    #[test]
    fn summary_roundtrip_json() {
        let mut s = OperationSummary::new(ModuleId::Cleaner, "scan");
        s.finish();
        let json = serde_json::to_string(&s).expect("serialize");
        let back: OperationSummary = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(s, back);
        assert!(back.is_success());
    }
}
