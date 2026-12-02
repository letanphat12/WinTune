//! SafetyManager: sessions, registry backups, audit ledger and rollback.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::models::{ActionType, CoreError, ModuleId, RiskLevel};
use crate::core::paths::AppPaths;
use crate::safety::ledger::{ActionRecord, AuditLedger, SessionRecord};
use crate::safety::registry_backup::RegistryBackupProvider;
use crate::safety::restore_point::{RestorePointProvider, RestorePointResult};

/// Reverts a single non-registry action (service, startup, power plan, ...).
pub trait RollbackExecutor: Send + Sync {
    fn revert_action(&self, action: &ActionRecord) -> Result<(), CoreError>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackItemFailure {
    pub action_id: Uuid,
    pub target: String,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RollbackReport {
    pub session_id: Option<Uuid>,
    pub total_attempted: usize,
    pub succeeded: usize,
    pub failed: Vec<RollbackItemFailure>,
}

impl RollbackReport {
    fn empty(session_id: Option<Uuid>) -> Self {
        Self {
            session_id,
            total_attempted: 0,
            succeeded: 0,
            failed: Vec::new(),
        }
    }

    pub fn is_all_succeeded(&self) -> bool {
        self.failed.is_empty() && self.succeeded == self.total_attempted
    }
}

/// Input for `SafetyManager::record_action`.
#[derive(Debug, Clone)]
pub struct NewAction {
    pub module: ModuleId,
    pub target: String,
    pub action_type: ActionType,
    pub risk_level: RiskLevel,
    pub description: String,
    pub before_value: serde_json::Value,
    pub after_value: serde_json::Value,
    pub reg_backup_path: Option<PathBuf>,
}

pub struct SafetyManager<R: RegistryBackupProvider, P: RestorePointProvider> {
    paths: AppPaths,
    reg_backup: R,
    restore_point: P,
    /// Serializes every read-modify-write of `audit_ledger.json`.
    ledger_lock: Mutex<()>,
}

impl<R: RegistryBackupProvider, P: RestorePointProvider> SafetyManager<R, P> {
    pub fn new(paths: AppPaths, reg_backup: R, restore_point: P) -> Self {
        Self {
            paths,
            reg_backup,
            restore_point,
            ledger_lock: Mutex::new(()),
        }
    }

    pub fn list_sessions(&self) -> Result<Vec<SessionRecord>, CoreError> {
        let _guard = self.lock();
        Ok(self.load()?.sessions)
    }

    pub fn begin_session(
        &self,
        title: impl Into<String>,
        create_restore_point: bool,
    ) -> Result<SessionRecord, CoreError> {
        let title = title.into();
        if title.trim().is_empty() {
            return Err(CoreError::Validation(
                "session title must not be empty".into(),
            ));
        }

        // Slow system call: run it outside the ledger lock.
        let (restore_point_created, restore_point_warning) = if create_restore_point {
            match self
                .restore_point
                .create_restore_point(&format!("WinTune Studio - {title}"))
            {
                Ok(result) => (result.created, restore_point_warning(&result)),
                Err(e) => (false, Some(format!("restore point not created: {e}"))),
            }
        } else {
            (false, None)
        };

        let session = SessionRecord {
            session_id: Uuid::new_v4(),
            title,
            created_at: Utc::now(),
            restore_point_created,
            restore_point_warning,
            actions: Vec::new(),
        };

        let _guard = self.lock();
        let mut ledger = self.load()?;
        ledger.sessions.push(session.clone());
        self.save(&ledger)?;
        Ok(session)
    }

    pub fn backup_registry_key(
        &self,
        session_id: Uuid,
        action_id: Uuid,
        key_path: &str,
    ) -> Result<PathBuf, CoreError> {
        if key_path.trim().is_empty() {
            return Err(CoreError::Validation(
                "registry key path must not be empty".into(),
            ));
        }
        {
            let _guard = self.lock();
            let mut ledger = self.load()?;
            if ledger.find_session_mut(session_id).is_none() {
                return Err(session_not_found(session_id));
            }
        }

        let dir = self.paths.reg_backups_dir.join(session_id.to_string());
        std::fs::create_dir_all(&dir)?;
        let file = dir.join(format!("{action_id}.reg"));
        self.reg_backup.export_key(key_path, &file)?;
        Ok(file)
    }

    pub fn record_action(
        &self,
        session_id: Uuid,
        new_action: NewAction,
    ) -> Result<ActionRecord, CoreError> {
        if new_action.target.trim().is_empty() {
            return Err(CoreError::Validation(
                "action target must not be empty".into(),
            ));
        }

        let _guard = self.lock();
        let mut ledger = self.load()?;
        let session = ledger
            .find_session_mut(session_id)
            .ok_or_else(|| session_not_found(session_id))?;

        let action = ActionRecord {
            action_id: Uuid::new_v4(),
            created_at: Utc::now(),
            module: new_action.module,
            target: new_action.target,
            action_type: new_action.action_type,
            risk_level: new_action.risk_level,
            description: new_action.description,
            before_value: new_action.before_value,
            after_value: new_action.after_value,
            reg_backup_path: new_action.reg_backup_path,
            rolled_back: false,
            rolled_back_at: None,
        };
        session.actions.push(action.clone());
        self.save(&ledger)?;
        Ok(action)
    }

    pub fn rollback_action(
        &self,
        action_id: Uuid,
        executor: &dyn RollbackExecutor,
    ) -> Result<RollbackReport, CoreError> {
        let _guard = self.lock();
        let mut ledger = self.load()?;

        let owner_session_id = ledger
            .sessions
            .iter()
            .find(|s| s.actions.iter().any(|a| a.action_id == action_id))
            .map(|s| s.session_id)
            .ok_or_else(|| CoreError::Validation(format!("action {action_id} not found")))?;

        let action = ledger
            .find_action_mut(action_id)
            .ok_or_else(|| CoreError::Validation(format!("action {action_id} not found")))?;

        let mut report = RollbackReport::empty(Some(owner_session_id));
        if action.rolled_back {
            return Ok(report);
        }

        report.total_attempted = 1;
        match self.revert(action, executor) {
            Ok(()) => {
                action.mark_rolled_back();
                report.succeeded = 1;
                self.save(&ledger)?;
            }
            Err(e) => report.failed.push(RollbackItemFailure {
                action_id,
                target: action.target.clone(),
                error: e.to_string(),
            }),
        }
        Ok(report)
    }

    pub fn rollback_session(
        &self,
        session_id: Uuid,
        executor: &dyn RollbackExecutor,
    ) -> Result<RollbackReport, CoreError> {
        let _guard = self.lock();
        let mut ledger = self.load()?;
        let session = ledger
            .find_session_mut(session_id)
            .ok_or_else(|| session_not_found(session_id))?;

        let mut report = RollbackReport::empty(Some(session_id));
        for action in session.actions.iter_mut().rev().filter(|a| !a.rolled_back) {
            report.total_attempted += 1;
            match self.revert(action, executor) {
                Ok(()) => {
                    action.mark_rolled_back();
                    report.succeeded += 1;
                }
                Err(e) => report.failed.push(RollbackItemFailure {
                    action_id: action.action_id,
                    target: action.target.clone(),
                    error: e.to_string(),
                }),
            }
        }

        self.save(&ledger)?;
        Ok(report)
    }

    fn revert(&self, action: &ActionRecord, executor: &dyn RollbackExecutor) -> Result<(), CoreError> {
        match &action.reg_backup_path {
            Some(path) => self.reg_backup.import_file(path),
            None => executor.revert_action(action),
        }
    }

    fn lock(&self) -> MutexGuard<'_, ()> {
        // The guarded data is `()`, so a poisoned lock is safe to recover.
        self.ledger_lock
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    fn load(&self) -> Result<AuditLedger, CoreError> {
        AuditLedger::load_or_empty(&self.paths.audit_ledger_path())
    }

    fn save(&self, ledger: &AuditLedger) -> Result<(), CoreError> {
        self.paths.ensure_dirs()?;
        ledger.save_atomic(&self.paths.audit_ledger_path())
    }
}

fn session_not_found(session_id: Uuid) -> CoreError {
    CoreError::Validation(format!("session {session_id} not found"))
}

/// Builds the warning text for a restore point that was skipped or only partly worked.
fn restore_point_warning(result: &RestorePointResult) -> Option<String> {
    match (&result.warning, &result.remediation) {
        (Some(w), Some(r)) => Some(format!("{w} ({r})")),
        (Some(w), None) => Some(w.clone()),
        (None, Some(r)) if !result.created => Some(r.clone()),
        (None, _) if !result.created => Some("restore point was not created".into()),
        _ => None,
    }
}
