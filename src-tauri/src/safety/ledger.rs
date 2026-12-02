//! Persistent audit ledger: every applied change, grouped by session.

use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::core::models::{ActionType, CoreError, ModuleId, RiskLevel};

/// Current on-disk schema version.
pub const LEDGER_VERSION: u32 = 1;

/// One change applied to the system, with enough data to undo it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionRecord {
    pub action_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub module: ModuleId,
    pub target: String,
    pub action_type: ActionType,
    pub risk_level: RiskLevel,
    pub description: String,
    pub before_value: serde_json::Value,
    pub after_value: serde_json::Value,
    pub reg_backup_path: Option<PathBuf>,
    pub rolled_back: bool,
    pub rolled_back_at: Option<DateTime<Utc>>,
}

impl ActionRecord {
    pub fn new(
        module: ModuleId,
        target: impl Into<String>,
        action_type: ActionType,
        risk_level: RiskLevel,
        description: impl Into<String>,
        before_value: serde_json::Value,
        after_value: serde_json::Value,
    ) -> Self {
        Self {
            action_id: Uuid::new_v4(),
            created_at: Utc::now(),
            module,
            target: target.into(),
            action_type,
            risk_level,
            description: description.into(),
            before_value,
            after_value,
            reg_backup_path: None,
            rolled_back: false,
            rolled_back_at: None,
        }
    }

    /// Marks the action as undone at the current time.
    pub fn mark_rolled_back(&mut self) {
        self.rolled_back = true;
        self.rolled_back_at = Some(Utc::now());
    }
}

/// A group of actions applied together (one batch / one user operation).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionRecord {
    pub session_id: Uuid,
    pub created_at: DateTime<Utc>,
    pub title: String,
    pub restore_point_created: bool,
    pub restore_point_warning: Option<String>,
    pub actions: Vec<ActionRecord>,
}

impl SessionRecord {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            session_id: Uuid::new_v4(),
            created_at: Utc::now(),
            title: title.into(),
            restore_point_created: false,
            restore_point_warning: None,
            actions: Vec::new(),
        }
    }
}

/// Root document stored at `backups\audit_ledger.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AuditLedger {
    pub version: u32,
    pub sessions: Vec<SessionRecord>,
}

impl Default for AuditLedger {
    fn default() -> Self {
        Self {
            version: LEDGER_VERSION,
            sessions: Vec::new(),
        }
    }
}

impl AuditLedger {
    /// Loads the ledger; a missing or empty file yields an empty ledger.
    pub fn load_or_empty(path: &Path) -> Result<Self, CoreError> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(CoreError::Io(e)),
        };
        if text.trim().is_empty() {
            return Ok(Self::default());
        }
        let ledger: Self = serde_json::from_str(&text)?;
        if ledger.version > LEDGER_VERSION {
            return Err(CoreError::Validation(format!(
                "audit ledger version {} is newer than supported version {}",
                ledger.version, LEDGER_VERSION
            )));
        }
        Ok(ledger)
    }

    /// Writes `<path>.tmp`, flushes it to disk, then renames it over `path`.
    pub fn save_atomic(&self, path: &Path) -> Result<(), CoreError> {
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let tmp = tmp_path(path);
        let json = serde_json::to_vec_pretty(self)?;
        {
            let mut file = fs::File::create(&tmp)?;
            file.write_all(&json)?;
            file.sync_all()?;
        }
        if let Err(e) = fs::rename(&tmp, path) {
            let _ = fs::remove_file(&tmp);
            return Err(CoreError::Io(e));
        }
        Ok(())
    }

    pub fn push_session(&mut self, session: SessionRecord) {
        self.sessions.push(session);
    }

    pub fn find_session_mut(&mut self, session_id: Uuid) -> Option<&mut SessionRecord> {
        self.sessions
            .iter_mut()
            .find(|s| s.session_id == session_id)
    }

    pub fn find_action_mut(&mut self, action_id: Uuid) -> Option<&mut ActionRecord> {
        self.sessions
            .iter_mut()
            .flat_map(|s| s.actions.iter_mut())
            .find(|a| a.action_id == action_id)
    }
}

fn tmp_path(path: &Path) -> PathBuf {
    let mut os = path.as_os_str().to_os_string();
    os.push(".tmp");
    PathBuf::from(os)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_action() -> ActionRecord {
        ActionRecord::new(
            ModuleId::Tweaks,
            r"HKCU\Software\Test",
            ActionType::RegistrySet,
            RiskLevel::Moderate,
            "set test value",
            serde_json::json!({ "value": 0 }),
            serde_json::json!({ "value": 1 }),
        )
    }

    #[test]
    fn missing_file_is_empty() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let ledger = AuditLedger::load_or_empty(&tmp.path().join("none.json")).expect("load");
        assert_eq!(ledger, AuditLedger::default());
        assert_eq!(ledger.version, LEDGER_VERSION);
    }

    #[test]
    fn save_load_roundtrip_and_find() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("backups").join("audit_ledger.json");

        let mut session = SessionRecord::new("batch");
        let action = sample_action();
        let action_id = action.action_id;
        let session_id = session.session_id;
        session.actions.push(action);

        let mut ledger = AuditLedger::default();
        ledger.push_session(session);
        ledger.save_atomic(&path).expect("save");
        assert!(!tmp_path(&path).exists());

        let mut back = AuditLedger::load_or_empty(&path).expect("load");
        assert_eq!(back, ledger);
        assert!(back.find_session_mut(session_id).is_some());

        back.find_action_mut(action_id).expect("action").mark_rolled_back();
        back.save_atomic(&path).expect("save again");
        let mut again = AuditLedger::load_or_empty(&path).expect("reload");
        let a = again.find_action_mut(action_id).expect("action");
        assert!(a.rolled_back && a.rolled_back_at.is_some());
        assert!(again.find_action_mut(Uuid::new_v4()).is_none());
    }

    #[test]
    fn newer_version_rejected() {
        let tmp = tempfile::tempdir().expect("tempdir");
        let path = tmp.path().join("l.json");
        fs::write(&path, r#"{"version":999,"sessions":[]}"#).expect("write");
        assert!(matches!(
            AuditLedger::load_or_empty(&path),
            Err(CoreError::Validation(_))
        ));
    }
}
