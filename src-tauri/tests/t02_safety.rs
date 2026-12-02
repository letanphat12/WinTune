//! T02 safety layer tests. Every provider is mocked; nothing touches the real
//! registry, reg.exe or PowerShell. All files live inside a `TempDir`.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tempfile::TempDir;
use uuid::Uuid;

use wintune_core::core::models::{ActionType, CoreError, ModuleId, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::safety::{
    ActionRecord, AuditLedger, NewAction, RegistryBackupProvider, RestorePointProvider,
    RestorePointResult, RollbackExecutor, SafetyManager, SessionRecord,
};

// ---------------------------------------------------------------- mocks

/// Fake `reg.exe`: records calls; `export_key` writes a dummy `.reg` inside the temp dir.
#[derive(Clone, Default)]
struct MockRegistryBackupProvider {
    exports: Arc<Mutex<Vec<(String, PathBuf)>>>,
    imports: Arc<Mutex<Vec<PathBuf>>>,
}

impl MockRegistryBackupProvider {
    fn exports(&self) -> Vec<(String, PathBuf)> {
        self.exports.lock().expect("lock").clone()
    }

    fn imports(&self) -> Vec<PathBuf> {
        self.imports.lock().expect("lock").clone()
    }
}

impl RegistryBackupProvider for MockRegistryBackupProvider {
    fn export_key(&self, key_path: &str, dest_reg_file: &Path) -> Result<(), CoreError> {
        if let Some(parent) = dest_reg_file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(
            dest_reg_file,
            format!("Windows Registry Editor Version 5.00\r\n\r\n[{key_path}]\r\n"),
        )?;
        self.exports
            .lock()
            .expect("lock")
            .push((key_path.to_string(), dest_reg_file.to_path_buf()));
        Ok(())
    }

    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError> {
        self.imports
            .lock()
            .expect("lock")
            .push(reg_file.to_path_buf());
        Ok(())
    }
}

/// Fake `Checkpoint-Computer`: returns a fixed result and records descriptions.
#[derive(Clone)]
struct MockRestorePointProvider {
    result: RestorePointResult,
    calls: Arc<Mutex<Vec<String>>>,
}

impl MockRestorePointProvider {
    fn new(result: RestorePointResult) -> Self {
        Self {
            result,
            calls: Arc::new(Mutex::new(Vec::new())),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }
}

impl RestorePointProvider for MockRestorePointProvider {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        self.calls.lock().expect("lock").push(description.to_string());
        Ok(self.result.clone())
    }
}

/// Fake non-registry rollback: records targets in call order, fails for listed targets.
#[derive(Default)]
struct MockRollbackExecutor {
    fail_targets: HashSet<String>,
    calls: Mutex<Vec<String>>,
}

impl MockRollbackExecutor {
    fn failing_on(targets: &[&str]) -> Self {
        Self {
            fail_targets: targets.iter().map(|t| t.to_string()).collect(),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().expect("lock").clone()
    }
}

impl RollbackExecutor for MockRollbackExecutor {
    fn revert_action(&self, action: &ActionRecord) -> Result<(), CoreError> {
        self.calls.lock().expect("lock").push(action.target.clone());
        if self.fail_targets.contains(&action.target) {
            return Err(CoreError::Validation(format!(
                "mock revert failed for {}",
                action.target
            )));
        }
        Ok(())
    }
}

// ---------------------------------------------------------------- helpers

type Manager = SafetyManager<MockRegistryBackupProvider, MockRestorePointProvider>;

struct Fixture {
    _tmp: TempDir,
    paths: AppPaths,
    manager: Manager,
    reg: MockRegistryBackupProvider,
    rp: MockRestorePointProvider,
}

fn fixture_with(rp_result: RestorePointResult) -> Fixture {
    let tmp = TempDir::new().expect("tempdir");
    let paths = AppPaths::from_root(tmp.path().join("WinTuneStudio"));
    let reg = MockRegistryBackupProvider::default();
    let rp = MockRestorePointProvider::new(rp_result);
    let manager = SafetyManager::new(paths.clone(), reg.clone(), rp.clone());
    Fixture {
        _tmp: tmp,
        paths,
        manager,
        reg,
        rp,
    }
}

fn fixture() -> Fixture {
    fixture_with(RestorePointResult::success("WinTune Studio - test"))
}

fn new_action(target: &str, reg_backup_path: Option<PathBuf>) -> NewAction {
    NewAction {
        module: ModuleId::StartupServices,
        target: target.to_string(),
        action_type: ActionType::ServiceStartType,
        risk_level: RiskLevel::Moderate,
        description: format!("change {target}"),
        before_value: serde_json::json!({ "start_type": "auto", "target": target }),
        after_value: serde_json::json!({ "start_type": "disabled", "target": target }),
        reg_backup_path,
    }
}

fn find_session(manager: &Manager, session_id: Uuid) -> SessionRecord {
    manager
        .list_sessions()
        .expect("list_sessions")
        .into_iter()
        .find(|s| s.session_id == session_id)
        .expect("session present")
}

fn find_action(session: &SessionRecord, action_id: Uuid) -> ActionRecord {
    session
        .actions
        .iter()
        .find(|a| a.action_id == action_id)
        .cloned()
        .expect("action present")
}

// ---------------------------------------------------------------- 1. sessions

#[test]
fn begin_session_without_restore_point() {
    let f = fixture();
    let session = f
        .manager
        .begin_session("Batch without RP", false)
        .expect("begin_session");

    assert_eq!(session.title, "Batch without RP");
    assert!(!session.restore_point_created);
    assert!(session.restore_point_warning.is_none());
    assert!(session.actions.is_empty());
    assert!(f.rp.calls().is_empty(), "restore point must not be requested");

    let stored = f.manager.list_sessions().expect("list");
    assert_eq!(stored, vec![session]);
}

#[test]
fn begin_session_with_restore_point_success() {
    let f = fixture();
    let session = f
        .manager
        .begin_session("Apply tweaks", true)
        .expect("begin_session");

    assert!(session.restore_point_created);
    assert!(session.restore_point_warning.is_none());
    assert_eq!(f.rp.calls(), vec!["WinTune Studio - Apply tweaks".to_string()]);

    let stored = find_session(&f.manager, session.session_id);
    assert_eq!(stored, session);
}

#[test]
fn begin_session_rejects_empty_title() {
    let f = fixture();
    let err = f.manager.begin_session("   ", true).expect_err("must fail");
    assert!(matches!(err, CoreError::Validation(_)));
    assert!(f.rp.calls().is_empty());
    assert!(f.manager.list_sessions().expect("list").is_empty());
}

// ---------------------------------------------------------------- 2. restore point disabled

#[test]
fn begin_session_when_system_restore_disabled_still_succeeds() {
    let f = fixture_with(RestorePointResult::skipped(
        "WinTune Studio - Disabled RP",
        "System Restore is disabled on this computer.",
        "Turn on system protection.",
    ));
    let session = f
        .manager
        .begin_session("Disabled RP", true)
        .expect("session must still be created");

    assert!(!session.restore_point_created);
    let warning = session
        .restore_point_warning
        .clone()
        .expect("warning must be set");
    assert!(warning.contains("System Restore is disabled"), "{warning}");
    assert!(warning.contains("Turn on system protection"), "{warning}");
    assert_eq!(f.rp.calls().len(), 1);

    let stored = find_session(&f.manager, session.session_id);
    assert_eq!(stored.restore_point_warning, Some(warning));
    assert!(!stored.restore_point_created);

    // The session is fully usable afterwards.
    let action = f
        .manager
        .record_action(session.session_id, new_action("SvcX", None))
        .expect("record_action");
    assert_eq!(find_session(&f.manager, session.session_id).actions, vec![action]);
}

// ---------------------------------------------------------------- 3. registry backup

#[test]
fn backup_registry_key_path_layout_and_rollback_uses_import() {
    let f = fixture();
    let session = f.manager.begin_session("Registry", false).expect("session");
    let sid = session.session_id;
    let backup_action_id = Uuid::new_v4();
    let key = r"HKCU\Software\WinTuneTest";

    let path = f
        .manager
        .backup_registry_key(sid, backup_action_id, key)
        .expect("backup");

    let expected = f
        .paths
        .reg_backups_dir
        .join(sid.to_string())
        .join(format!("{backup_action_id}.reg"));
    assert_eq!(path, expected);
    assert!(path.is_file(), "mock export must have written the file");
    assert_eq!(
        path.file_name().and_then(|n| n.to_str()),
        Some(format!("{backup_action_id}.reg").as_str())
    );
    assert_eq!(
        path.parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str()),
        Some(sid.to_string().as_str())
    );
    assert_eq!(f.reg.exports(), vec![(key.to_string(), expected.clone())]);

    // Action with reg_backup_path -> rollback goes through import_file, not the executor.
    let mut na = new_action(key, Some(path.clone()));
    na.module = ModuleId::Tweaks;
    na.action_type = ActionType::RegistrySet;
    let action = f.manager.record_action(sid, na).expect("record");
    assert_eq!(action.reg_backup_path.as_deref(), Some(path.as_path()));

    let executor = MockRollbackExecutor::default();
    let report = f
        .manager
        .rollback_action(action.action_id, &executor)
        .expect("rollback");

    assert_eq!(report.total_attempted, 1);
    assert_eq!(report.succeeded, 1);
    assert!(report.is_all_succeeded());
    assert_eq!(f.reg.imports(), vec![path]);
    assert!(executor.calls().is_empty(), "executor must not be used");
    assert!(find_action(&find_session(&f.manager, sid), action.action_id).rolled_back);
}

#[test]
fn backup_registry_key_rejects_unknown_session_and_empty_key() {
    let f = fixture();
    let session = f.manager.begin_session("Registry", false).expect("session");

    let err = f
        .manager
        .backup_registry_key(Uuid::new_v4(), Uuid::new_v4(), r"HKCU\Software\X")
        .expect_err("unknown session");
    assert!(matches!(err, CoreError::Validation(_)));

    let err = f
        .manager
        .backup_registry_key(session.session_id, Uuid::new_v4(), "  ")
        .expect_err("empty key");
    assert!(matches!(err, CoreError::Validation(_)));

    assert!(f.reg.exports().is_empty());
}

// ---------------------------------------------------------------- 4. atomic ledger

#[test]
fn record_action_persists_atomically_and_roundtrips() {
    let f = fixture();
    let session = f.manager.begin_session("Persist", false).expect("session");
    let sid = session.session_id;

    let a1 = f
        .manager
        .record_action(sid, new_action("SvcA", None))
        .expect("record a1");
    let a2 = f
        .manager
        .record_action(sid, new_action("SvcB", None))
        .expect("record a2");

    let ledger_path = f.paths.audit_ledger_path();
    assert!(ledger_path.is_file(), "audit_ledger.json must exist");
    assert_eq!(
        ledger_path.file_name().and_then(|n| n.to_str()),
        Some("audit_ledger.json")
    );
    let tmp_file = f.paths.backups_dir.join("audit_ledger.json.tmp");
    assert!(!tmp_file.exists(), "temp file must be renamed away");

    // Raw file is valid JSON with the expected shape.
    let raw: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&ledger_path).expect("read")).expect("json");
    assert_eq!(raw["version"], serde_json::json!(1));
    assert_eq!(raw["sessions"].as_array().map(Vec::len), Some(1));

    // Reading back through the manager and directly from disk must match.
    let sessions = f.manager.list_sessions().expect("list");
    let on_disk = AuditLedger::load_or_empty(&ledger_path).expect("load");
    assert_eq!(sessions, on_disk.sessions);
    assert_eq!(sessions.len(), 1);

    let stored = &sessions[0];
    assert_eq!(stored.session_id, sid);
    assert_eq!(stored.title, "Persist");
    assert_eq!(stored.actions, vec![a1.clone(), a2.clone()]);

    let s1 = &stored.actions[0];
    assert_eq!(s1.module, ModuleId::StartupServices);
    assert_eq!(s1.target, "SvcA");
    assert_eq!(s1.action_type, ActionType::ServiceStartType);
    assert_eq!(s1.risk_level, RiskLevel::Moderate);
    assert_eq!(s1.description, "change SvcA");
    assert_eq!(
        s1.before_value,
        serde_json::json!({ "start_type": "auto", "target": "SvcA" })
    );
    assert_eq!(
        s1.after_value,
        serde_json::json!({ "start_type": "disabled", "target": "SvcA" })
    );
    assert!(s1.reg_backup_path.is_none());
    assert!(!s1.rolled_back);
    assert!(s1.rolled_back_at.is_none());

    // A fresh manager on the same folder sees the same data.
    let reopened = SafetyManager::new(
        f.paths.clone(),
        MockRegistryBackupProvider::default(),
        MockRestorePointProvider::new(RestorePointResult::success("x")),
    );
    assert_eq!(reopened.list_sessions().expect("list"), sessions);
}

#[test]
fn record_action_rejects_unknown_session_and_empty_target() {
    let f = fixture();
    let session = f.manager.begin_session("Validate", false).expect("session");

    let err = f
        .manager
        .record_action(Uuid::new_v4(), new_action("SvcA", None))
        .expect_err("unknown session");
    assert!(matches!(err, CoreError::Validation(_)));

    let err = f
        .manager
        .record_action(session.session_id, new_action("  ", None))
        .expect_err("empty target");
    assert!(matches!(err, CoreError::Validation(_)));

    assert!(find_session(&f.manager, session.session_id).actions.is_empty());
}

// ---------------------------------------------------------------- 5. single rollback

#[test]
fn rollback_action_single_then_idempotent() {
    let f = fixture();
    let session = f.manager.begin_session("Single", false).expect("session");
    let sid = session.session_id;
    let action = f
        .manager
        .record_action(sid, new_action("SvcA", None))
        .expect("record");

    let executor = MockRollbackExecutor::default();
    let report = f
        .manager
        .rollback_action(action.action_id, &executor)
        .expect("rollback");
    assert_eq!(report.session_id, Some(sid));
    assert_eq!(report.total_attempted, 1);
    assert_eq!(report.succeeded, 1);
    assert!(report.failed.is_empty());
    assert!(report.is_all_succeeded());
    assert_eq!(executor.calls(), vec!["SvcA".to_string()]);

    let stored = find_action(&find_session(&f.manager, sid), action.action_id);
    assert!(stored.rolled_back);
    assert!(stored.rolled_back_at.is_some());

    // Second call: already rolled back -> nothing attempted.
    let again = f
        .manager
        .rollback_action(action.action_id, &executor)
        .expect("rollback again");
    assert_eq!(again.session_id, Some(sid));
    assert_eq!(again.total_attempted, 0);
    assert_eq!(again.succeeded, 0);
    assert!(again.failed.is_empty());
    assert_eq!(executor.calls().len(), 1, "executor must not run again");
    assert!(f.reg.imports().is_empty());
}

#[test]
fn rollback_action_unknown_id_errors() {
    let f = fixture();
    f.manager.begin_session("Empty", false).expect("session");
    let executor = MockRollbackExecutor::default();
    let err = f
        .manager
        .rollback_action(Uuid::new_v4(), &executor)
        .expect_err("unknown action");
    assert!(matches!(err, CoreError::Validation(_)));
    assert!(executor.calls().is_empty());
}

// ---------------------------------------------------------------- 6. reverse order

#[test]
fn rollback_session_reverts_in_reverse_order() {
    let f = fixture();
    let session = f.manager.begin_session("Order", false).expect("session");
    let sid = session.session_id;
    for t in ["A1", "A2", "A3"] {
        f.manager
            .record_action(sid, new_action(t, None))
            .expect("record");
    }

    let executor = MockRollbackExecutor::default();
    let report = f.manager.rollback_session(sid, &executor).expect("rollback");

    assert_eq!(
        executor.calls(),
        vec!["A3".to_string(), "A2".to_string(), "A1".to_string()]
    );
    assert_eq!(report.session_id, Some(sid));
    assert_eq!(report.total_attempted, 3);
    assert_eq!(report.succeeded, 3);
    assert!(report.is_all_succeeded());

    let stored = find_session(&f.manager, sid);
    assert!(stored.actions.iter().all(|a| a.rolled_back && a.rolled_back_at.is_some()));

    // Nothing left to undo.
    let again = f.manager.rollback_session(sid, &executor).expect("again");
    assert_eq!(again.total_attempted, 0);
    assert_eq!(executor.calls().len(), 3);
}

// ---------------------------------------------------------------- 7. partial failure

#[test]
fn rollback_session_partial_failure_continues() {
    let f = fixture();
    let session = f.manager.begin_session("Partial", false).expect("session");
    let sid = session.session_id;
    let a1 = f.manager.record_action(sid, new_action("A1", None)).expect("a1");
    let a2 = f.manager.record_action(sid, new_action("A2", None)).expect("a2");
    let a3 = f.manager.record_action(sid, new_action("A3", None)).expect("a3");

    let executor = MockRollbackExecutor::failing_on(&["A2"]);
    let report = f.manager.rollback_session(sid, &executor).expect("rollback");

    assert_eq!(
        executor.calls(),
        vec!["A3".to_string(), "A2".to_string(), "A1".to_string()]
    );
    assert_eq!(report.total_attempted, 3);
    assert_eq!(report.succeeded, 2);
    assert_eq!(report.failed.len(), 1);
    assert!(!report.is_all_succeeded());
    assert_eq!(report.failed[0].action_id, a2.action_id);
    assert_eq!(report.failed[0].target, "A2");
    assert!(report.failed[0].error.contains("mock revert failed"));

    let stored = find_session(&f.manager, sid);
    let s1 = find_action(&stored, a1.action_id);
    let s2 = find_action(&stored, a2.action_id);
    let s3 = find_action(&stored, a3.action_id);
    assert!(s3.rolled_back && s3.rolled_back_at.is_some());
    assert!(!s2.rolled_back && s2.rolled_back_at.is_none());
    assert!(s1.rolled_back && s1.rolled_back_at.is_some());

    // Retrying with a working executor only touches the failed action.
    let retry_exec = MockRollbackExecutor::default();
    let retry = f.manager.rollback_session(sid, &retry_exec).expect("retry");
    assert_eq!(retry_exec.calls(), vec!["A2".to_string()]);
    assert_eq!(retry.total_attempted, 1);
    assert_eq!(retry.succeeded, 1);
    assert!(retry.is_all_succeeded());
    assert!(find_action(&find_session(&f.manager, sid), a2.action_id).rolled_back);
}
