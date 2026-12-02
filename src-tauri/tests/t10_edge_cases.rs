//! T10 — Edge case thực tế trên laptop Windows 10/11, dùng mock hoàn toàn
//! (không chạm Registry / sc.exe / powercfg / System Restore thật).
//!
//! 1. Standard User (không có quyền Admin)
//! 2. Locked file (WinError 32) khi dọn rác
//! 3. Windows Home thiếu service (TermService)
//! 4. System Restore bị tắt / giới hạn 24h
//! 5. Modern Standby không hỗ trợ Ultimate Performance

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use tempfile::TempDir;

use wintune_core::adapters::windows::power::{
    PowerCfgProvider, PowerPlanInfo, GUID_BALANCED, GUID_HIGH_PERFORMANCE,
    GUID_ULTIMATE_PERFORMANCE,
};
use wintune_core::adapters::windows::services::{
    safe_set_start_mode, ServiceItem, ServiceProvider, ServiceStartMode, ServiceStatus,
};
use wintune_core::adapters::windows::tweaks::{
    apply_preset, apply_tweak, RegValueData, RegistryValueProvider, TweakId, TweakPreset,
    TweaksRollbackExecutor,
};
use wintune_core::core::models::{ActionType, CoreError, ModuleId, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::core::uac::{UacProvider, UacStatus};
use wintune_core::safety::{
    RegistryBackupProvider, RestorePointProvider, RestorePointResult, SafetyManager,
};

const V_HAGS: &str = "HwSchMode";
const V_GAME_DVR: &str = "GameDVR_Enabled";

fn is_hklm(key: &str) -> bool {
    let upper = key.trim().to_ascii_uppercase();
    upper.starts_with("HKLM") || upper.starts_with("HKEY_LOCAL_MACHINE")
}

struct MockUac {
    elevated: bool,
    relaunch_requests: Mutex<Vec<(PathBuf, Vec<String>)>>,
}

impl MockUac {
    fn new(elevated: bool) -> Self {
        Self {
            elevated,
            relaunch_requests: Mutex::new(Vec::new()),
        }
    }
}

impl UacProvider for MockUac {
    fn is_elevated(&self) -> Result<bool, CoreError> {
        Ok(self.elevated)
    }

    fn restart_as_admin(&self, exe_path: &Path, args: &[&str]) -> Result<(), CoreError> {
        self.relaunch_requests.lock().unwrap().push((
            exe_path.to_path_buf(),
            args.iter().map(|a| (*a).to_string()).collect(),
        ));
        Ok(())
    }
}

struct MockReg {
    values: Mutex<HashMap<String, RegValueData>>,
    deny_hklm_writes: bool,
}

impl MockReg {
    fn new(deny_hklm_writes: bool) -> Self {
        Self {
            values: Mutex::new(HashMap::new()),
            deny_hklm_writes,
        }
    }

    fn seed(&self, name: &str, data: RegValueData) {
        self.values
            .lock()
            .unwrap()
            .insert(name.to_ascii_lowercase(), data);
    }

    fn get(&self, name: &str) -> RegValueData {
        self.values
            .lock()
            .unwrap()
            .get(&name.to_ascii_lowercase())
            .cloned()
            .unwrap_or(RegValueData::Absent)
    }
}

impl RegistryValueProvider for MockReg {
    fn read_value(&self, _hive_key: &str, value_name: &str) -> Result<RegValueData, CoreError> {
        Ok(self.get(value_name))
    }

    fn write_value(
        &self,
        hive_key: &str,
        value_name: &str,
        value: &RegValueData,
    ) -> Result<(), CoreError> {
        if self.deny_hklm_writes && is_hklm(hive_key) {
            return Err(CoreError::PermissionDenied(format!(
                "mock: Access is denied writing {hive_key}\\{value_name}"
            )));
        }
        let mut map = self.values.lock().unwrap();
        match value {
            RegValueData::Absent => {
                map.remove(&value_name.to_ascii_lowercase());
            }
            other => {
                map.insert(value_name.to_ascii_lowercase(), other.clone());
            }
        }
        Ok(())
    }
}

struct MockRegBackup {
    deny_hklm: bool,
}

impl RegistryBackupProvider for MockRegBackup {
    fn export_key(&self, key_path: &str, dest_reg_file: &Path) -> Result<(), CoreError> {
        if self.deny_hklm && is_hklm(key_path) {
            return Err(CoreError::PermissionDenied(format!(
                "mock: reg.exe export {key_path}: Access is denied."
            )));
        }
        if let Some(parent) = dest_reg_file.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(
            dest_reg_file,
            format!("Windows Registry Editor Version 5.00\r\n\r\n[{key_path}]\r\n; mock export\r\n"),
        )?;
        Ok(())
    }

    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError> {
        if reg_file.is_file() {
            Ok(())
        } else {
            Err(CoreError::Validation(format!(
                "mock: missing backup {}",
                reg_file.display()
            )))
        }
    }
}

#[derive(Clone, Copy)]
enum RpMode {
    Created,
    Disabled,
    Within24h,
    AdminRequired,
    HardError,
}

struct MockRestorePoint {
    mode: RpMode,
}

impl RestorePointProvider for MockRestorePoint {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        match self.mode {
            RpMode::Created => Ok(RestorePointResult::success(description)),
            RpMode::Disabled => Ok(RestorePointResult::skipped(
                description,
                "System Restore is disabled",
                "Bật System Protection trong sysdm.cpl",
            )),
            RpMode::Within24h => Ok(RestorePointResult::skipped(
                description,
                "A restore point was already created in the last 24 hours",
                "Thử lại sau 24 giờ; backup .reg vẫn được tạo cho mọi thay đổi",
            )),
            RpMode::AdminRequired => Ok(RestorePointResult::skipped(
                description,
                "Creating a restore point requires Administrator rights.",
                "Restart WinTune Studio as Administrator to enable restore points.",
            )),
            RpMode::HardError => Err(CoreError::Win32 {
                api: "Checkpoint-Computer".to_string(),
                code: 1440,
                message: "restore point already created within the past 1440 minutes".to_string(),
            }),
        }
    }
}

struct MockPower {
    active: RwLock<String>,
    ultimate_supported: bool,
    ultimate_installed: RwLock<bool>,
}

impl MockPower {
    fn new(active: &str, ultimate_supported: bool) -> Self {
        Self {
            active: RwLock::new(active.to_string()),
            ultimate_supported,
            ultimate_installed: RwLock::new(false),
        }
    }

    fn active_guid(&self) -> String {
        self.active.read().unwrap().clone()
    }

    fn known(&self) -> Vec<(&'static str, &'static str)> {
        let mut v = vec![
            (GUID_BALANCED, "Balanced"),
            (GUID_HIGH_PERFORMANCE, "High performance"),
        ];
        if *self.ultimate_installed.read().unwrap() {
            v.push((GUID_ULTIMATE_PERFORMANCE, "Ultimate Performance"));
        }
        v
    }
}

impl PowerCfgProvider for MockPower {
    fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError> {
        let active = self.active_guid();
        Ok(self
            .known()
            .into_iter()
            .map(|(g, n)| PowerPlanInfo {
                guid: g.to_string(),
                name: n.to_string(),
                is_active: g.eq_ignore_ascii_case(&active),
            })
            .collect())
    }

    fn active_plan(&self) -> Result<PowerPlanInfo, CoreError> {
        let active = self.active_guid();
        let name = self
            .known()
            .into_iter()
            .find(|(g, _)| g.eq_ignore_ascii_case(&active))
            .map_or_else(|| "Custom".to_string(), |(_, n)| n.to_string());
        Ok(PowerPlanInfo {
            guid: active,
            name,
            is_active: true,
        })
    }

    fn set_active_plan(&self, guid: &str) -> Result<(), CoreError> {
        if !self.known().iter().any(|(g, _)| g.eq_ignore_ascii_case(guid)) {
            return Err(CoreError::Validation(format!(
                "mock: power plan {guid} does not exist"
            )));
        }
        *self.active.write().unwrap() = guid.to_string();
        Ok(())
    }

    fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError> {
        if self.ultimate_supported {
            *self.ultimate_installed.write().unwrap() = true;
            Ok(Some(GUID_ULTIMATE_PERFORMANCE.to_string()))
        } else {
            Ok(None)
        }
    }
}

#[derive(Clone, Copy)]
enum MissingStyle {
    Win32NotFound,
    Validation,
}

struct HomeEditionServices {
    style: MissingStyle,
    calls: Mutex<Vec<(String, ServiceStartMode)>>,
}

impl HomeEditionServices {
    fn new(style: MissingStyle) -> Self {
        Self {
            style,
            calls: Mutex::new(Vec::new()),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.lock().unwrap().len()
    }
}

impl ServiceProvider for HomeEditionServices {
    fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError> {
        Ok(vec![ServiceItem {
            name: "SysMain".to_string(),
            display_name: "SysMain".to_string(),
            status: ServiceStatus::Running,
            start_mode: ServiceStartMode::Automatic,
            risk_level: RiskLevel::Moderate,
            protected: false,
            description: "Superfetch".to_string(),
        }])
    }

    fn set_start_mode(&self, service_name: &str, mode: ServiceStartMode) -> Result<(), CoreError> {
        self.calls
            .lock()
            .unwrap()
            .push((service_name.to_string(), mode));
        if service_name.eq_ignore_ascii_case("TermService") {
            return Err(match self.style {
                MissingStyle::Win32NotFound => CoreError::Win32 {
                    api: "sc.exe config".to_string(),
                    code: 1060,
                    message: "The specified service does not exist as an installed service."
                        .to_string(),
                },
                MissingStyle::Validation => CoreError::Validation(format!(
                    "service `{service_name}` không tồn tại trên phiên bản Windows này"
                )),
            });
        }
        Ok(())
    }
}

fn make_safety(
    deny_hklm_backup: bool,
    rp: RpMode,
) -> (TempDir, AppPaths, SafetyManager<MockRegBackup, MockRestorePoint>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::from_root(dir.path().to_path_buf());
    paths.ensure_dirs().expect("ensure_dirs");
    let safety = SafetyManager::new(
        paths.clone(),
        MockRegBackup {
            deny_hklm: deny_hklm_backup,
        },
        MockRestorePoint { mode: rp },
    );
    (dir, paths, safety)
}

fn ledger_action_count(paths: &AppPaths) -> usize {
    let path = paths.audit_ledger_path();
    if !path.exists() {
        return 0;
    }
    let text = fs::read_to_string(&path).expect("read ledger");
    let json: serde_json::Value = serde_json::from_str(&text).expect("parse ledger");
    json["sessions"].as_array().map_or(0, |sessions| {
        sessions
            .iter()
            .map(|s| s["actions"].as_array().map_or(0, Vec::len))
            .sum()
    })
}

#[test]
fn t10_standard_user_uac_status() {
    let uac = MockUac::new(false);
    assert!(uac.supports_elevation());
    let st: UacStatus = uac.status().expect("status");
    assert!(!st.is_admin);
    assert!(st.can_elevate);
    assert_eq!(st.mode_label, "Standard User");

    let exe = Path::new(r"C:\Program Files\WinTune Studio\wintune-studio.exe");
    uac.restart_as_admin(exe, &["--resume", "tweaks"])
        .expect("relaunch request");
    let reqs = uac.relaunch_requests.lock().unwrap();
    assert_eq!(reqs.len(), 1);
    assert_eq!(reqs[0].0, exe);
    assert_eq!(reqs[0].1, vec!["--resume".to_string(), "tweaks".to_string()]);

    let admin = MockUac::new(true).status().expect("status admin");
    assert!(admin.is_admin);
    assert!(!admin.can_elevate);
    assert_eq!(admin.mode_label, "Administrator");
}

#[test]
fn t10_standard_user_hags_denied_by_backup_no_fake_action() {
    assert_eq!(TweakId::EnableHags.risk_level(), RiskLevel::Advanced);

    let (_dir, paths, safety) = make_safety(true, RpMode::Created);
    let reg = MockReg::new(true);
    let session = safety.begin_session("T10 std user backup", false).unwrap();

    let err = apply_tweak(&reg, &safety, session.session_id, TweakId::EnableHags, true)
        .expect_err("HKLM backup must be denied for Standard User");
    assert!(
        matches!(err, CoreError::PermissionDenied(_)),
        "expected PermissionDenied, got {err:?}"
    );

    assert_eq!(reg.get(V_HAGS), RegValueData::Absent, "registry must be untouched");
    assert_eq!(ledger_action_count(&paths), 0, "no fake action in ledger");
    let s = safety
        .list_sessions()
        .unwrap()
        .into_iter()
        .find(|s| s.session_id == session.session_id)
        .expect("session persisted");
    assert!(s.actions.is_empty());
}

#[test]
fn t10_standard_user_hags_denied_by_registry_no_fake_action() {
    let (_dir, paths, safety) = make_safety(false, RpMode::Created);
    let reg = MockReg::new(true);
    let session = safety.begin_session("T10 std user registry", false).unwrap();

    let err = apply_tweak(&reg, &safety, session.session_id, TweakId::EnableHags, true)
        .expect_err("HKLM write must be denied for Standard User");
    assert!(
        matches!(err, CoreError::PermissionDenied(_)),
        "expected PermissionDenied, got {err:?}"
    );

    assert_eq!(reg.get(V_HAGS), RegValueData::Absent);
    assert_eq!(ledger_action_count(&paths), 0, "no fake action in ledger");
}

#[test]
fn t10_standard_user_gaming_preset_partial_success() {
    let (_dir, paths, safety) = make_safety(true, RpMode::AdminRequired);
    let reg = MockReg::new(true);
    reg.seed(V_GAME_DVR, RegValueData::Dword(1));
    let power = MockPower::new(GUID_BALANCED, true);

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::GamingHeavy, true)
            .expect("preset must not abort for Standard User");

    assert_eq!(summary.failed, 1, "only EnableHags should fail: {:?}", summary.messages);
    assert!(summary.succeeded >= 4, "succeeded = {}", summary.succeeded);
    assert!(!summary.is_success());
    assert!(
        summary.messages.iter().any(|m| {
            let lower = m.to_ascii_lowercase();
            m.contains("HAGS") && (lower.contains("permission denied") || lower.contains("access is denied"))
        }),
        "missing HAGS failure message: {:?}",
        summary.messages
    );

    assert_eq!(reg.get(V_HAGS), RegValueData::Absent);
    assert_eq!(reg.get(V_GAME_DVR), RegValueData::Dword(0));
    assert_eq!(power.active_guid(), GUID_ULTIMATE_PERFORMANCE);

    assert!(!session.restore_point_created);
    let warn = session
        .restore_point_warning
        .as_deref()
        .expect("restore point warning for Standard User");
    assert!(warn.contains("Administrator"), "warning = {warn}");

    assert_eq!(session.actions.len(), summary.succeeded as usize);
    assert!(session.actions.iter().all(|a| !a.target.contains(V_HAGS)));
    assert_eq!(ledger_action_count(&paths), summary.succeeded as usize);
}

#[cfg(windows)]
mod locked_file {
    use std::fs::{self, OpenOptions};
    use std::os::windows::fs::OpenOptionsExt;

    use wintune_core::adapters::windows::cleaner::{
        clean_junk, scan_junk, BrowserProcessChecker, CategoryPaths, JunkCategoryId,
    };
    use wintune_core::core::cancellation::CancellationToken;

    const ERROR_SHARING_VIOLATION: i32 = 32;

    struct NoBrowser;

    impl BrowserProcessChecker for NoBrowser {
        fn running_browsers(&self) -> Vec<String> {
            Vec::new()
        }
    }

    #[test]
    fn t10_locked_file_skipped_and_rest_cleaned() {
        let dir = tempfile::tempdir().expect("tempdir");
        let root = dir.path().join("junk_root");
        let nested = root.join("nested");
        fs::create_dir_all(&nested).unwrap();

        let free_a = root.join("a.tmp");
        let free_b = nested.join("b.log");
        let locked = root.join("locked.tmp");
        fs::write(&free_a, vec![1u8; 1024]).unwrap();
        fs::write(&free_b, vec![2u8; 2048]).unwrap();
        fs::write(&locked, vec![3u8; 4096]).unwrap();

        let handle = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&locked)
            .expect("open locked file");

        let probe = OpenOptions::new().write(true).open(&locked);
        let probe_err = probe.expect_err("file must be locked by the OS");
        assert_eq!(probe_err.raw_os_error(), Some(ERROR_SHARING_VIOLATION));

        let paths = CategoryPaths {
            windows_temp: vec![root.clone()],
            ..Default::default()
        };
        let cancel = CancellationToken::new();

        let items = scan_junk(&paths, &NoBrowser, &cancel).expect("scan_junk");
        let temp = items
            .iter()
            .find(|i| i.category == JunkCategoryId::WindowsTemp)
            .expect("WindowsTemp item");
        assert_eq!(temp.file_count, 3);
        assert_eq!(temp.total_bytes, 1024 + 2048 + 4096, "locked file must be counted");
        assert!(temp.browser_running_warning.is_none());

        let report = clean_junk(&items, &[JunkCategoryId::WindowsTemp], &cancel)
            .expect("clean_junk must not return Err on locked file");

        assert!(report.skipped_locked >= 1, "report = {report:?}");
        assert_eq!(report.deleted_files, 2, "report = {report:?}");
        assert_eq!(report.freed_bytes, 1024 + 2048);
        assert!(report.errors.is_empty(), "errors = {:?}", report.errors);
        assert!(!report.cancelled);

        assert!(root.is_dir(), "root folder must be kept");
        assert!(!free_a.exists());
        assert!(!free_b.exists());
        assert!(!nested.exists(), "empty sub-folder should be removed");
        assert!(locked.exists(), "locked file must be left intact");

        drop(handle);
        fs::remove_file(&locked).expect("file deletable after unlock");
    }
}

#[test]
fn t10_home_edition_missing_service_win32_1060() {
    let svc = HomeEditionServices::new(MissingStyle::Win32NotFound);
    let listed = svc.list_services().unwrap();
    assert!(!listed.iter().any(|s| s.name.eq_ignore_ascii_case("TermService")));

    let err = safe_set_start_mode(&svc, "TermService", ServiceStartMode::Disabled)
        .expect_err("missing service must be a controlled error");
    assert!(
        matches!(err, CoreError::Win32 { code: 1060, .. }),
        "expected Win32 1060, got {err:?}"
    );
    assert_eq!(svc.call_count(), 1);
    assert_eq!(
        svc.calls.lock().unwrap()[0],
        ("TermService".to_string(), ServiceStartMode::Disabled)
    );

    safe_set_start_mode(&svc, "SysMain", ServiceStartMode::Manual).expect("SysMain ok");
    assert_eq!(svc.call_count(), 2);
}

#[test]
fn t10_home_edition_missing_service_validation() {
    let svc = HomeEditionServices::new(MissingStyle::Validation);
    let err = safe_set_start_mode(&svc, "TermService", ServiceStartMode::Disabled)
        .expect_err("missing service must be a controlled error");
    assert!(
        matches!(err, CoreError::Validation(_)),
        "expected Validation, got {err:?}"
    );
    assert_eq!(svc.call_count(), 1);
}

#[test]
fn t10_protected_services_blocked_before_provider() {
    let svc = HomeEditionServices::new(MissingStyle::Win32NotFound);
    for name in ["WinDefend", "BFE", "mpssvc", "wuauserv", "  windefend  ", "MPSSVC"] {
        let err = safe_set_start_mode(&svc, name, ServiceStartMode::Disabled)
            .expect_err("protected service must be rejected");
        assert!(
            matches!(err, CoreError::PermissionDenied(_)),
            "{name}: expected PermissionDenied, got {err:?}"
        );
    }
    assert_eq!(svc.call_count(), 0, "provider must never be touched");
}

#[test]
fn t10_restore_disabled_session_still_works() {
    let (_dir, paths, safety) = make_safety(false, RpMode::Disabled);
    let reg = MockReg::new(false);
    reg.seed(V_GAME_DVR, RegValueData::Dword(1));

    let session = safety
        .begin_session("Test RP disabled", true)
        .expect("Zero-Brick fallback: session must still start");
    assert!(!session.restore_point_created);
    let warn = session
        .restore_point_warning
        .as_deref()
        .expect("warning must be present");
    assert!(warn.contains("System Restore is disabled"), "warning = {warn}");
    assert!(warn.contains("sysdm.cpl"), "warning = {warn}");

    let action = apply_tweak(&reg, &safety, session.session_id, TweakId::DisableGameDvr, true)
        .expect("tweak must still apply without restore point");
    assert_eq!(action.module, ModuleId::Tweaks);
    assert_eq!(action.action_type, ActionType::RegistrySet);
    assert_eq!(reg.get(V_GAME_DVR), RegValueData::Dword(0));

    let backup = action
        .reg_backup_path
        .as_ref()
        .expect("Moderate tweak must have .reg backup");
    assert!(backup.is_file(), "backup missing: {backup:?}");
    assert_eq!(backup.extension().and_then(|e| e.to_str()), Some("reg"));
    let content = fs::read_to_string(backup).unwrap();
    assert!(content.starts_with("Windows Registry Editor Version 5.00"));

    assert_eq!(ledger_action_count(&paths), 1);
    let stored = safety
        .list_sessions()
        .unwrap()
        .into_iter()
        .find(|s| s.session_id == session.session_id)
        .expect("session in ledger");
    assert!(!stored.restore_point_created);
    assert_eq!(stored.restore_point_warning.as_deref(), Some(warn));
    assert_eq!(stored.actions.len(), 1);
}

#[test]
fn t10_restore_24h_limit_and_hard_error_fallback() {
    let (_d1, _p1, safety_24h) = make_safety(false, RpMode::Within24h);
    let s = safety_24h
        .begin_session("Test RP 24h", true)
        .expect("24h limit must not block session");
    assert!(!s.restore_point_created);
    let w = s.restore_point_warning.expect("24h warning");
    assert!(w.contains("24 hours"), "warning = {w}");
    assert!(w.contains("24 giờ"), "warning = {w}");

    let (_d2, paths, safety_err) = make_safety(false, RpMode::HardError);
    let s = safety_err
        .begin_session("Test RP error", true)
        .expect("provider Err must not block session");
    assert!(!s.restore_point_created);
    let w = s.restore_point_warning.expect("error warning");
    assert!(w.contains("1440"), "warning = {w}");

    let reg = MockReg::new(false);
    apply_tweak(&reg, &safety_err, s.session_id, TweakId::DisableGameDvr, true)
        .expect("tweak still recorded");
    assert_eq!(ledger_action_count(&paths), 1);
}

#[test]
fn t10_modern_standby_fallback_to_high_performance_and_rollback() {
    let (_dir, paths, safety) = make_safety(false, RpMode::Created);
    let reg = MockReg::new(false);
    let power = MockPower::new(GUID_BALANCED, false);

    assert_eq!(power.ensure_ultimate_performance().unwrap(), None);
    assert!(
        power.set_active_plan(GUID_ULTIMATE_PERFORMANCE).is_err(),
        "Ultimate GUID must not exist on Modern Standby"
    );
    assert_eq!(power.active_guid(), GUID_BALANCED);

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::GamingHeavy, false)
            .expect("GamingHeavy must succeed with fallback");

    assert!(summary.is_success(), "messages = {:?}", summary.messages);
    assert_eq!(power.active_guid(), GUID_HIGH_PERFORMANCE);
    assert!(
        summary
            .messages
            .iter()
            .any(|m| m.contains("Ultimate Performance") && m.contains("High Performance")),
        "fallback message missing: {:?}",
        summary.messages
    );
    assert!(!session.restore_point_created);
    assert!(session.restore_point_warning.is_none());

    let plan_action = session
        .actions
        .iter()
        .find(|a| a.action_type == ActionType::PowerPlan)
        .expect("PowerPlan action recorded");
    assert_eq!(plan_action.module, ModuleId::Tweaks);
    assert_eq!(plan_action.before_value.as_str(), Some(GUID_BALANCED));
    assert_eq!(plan_action.after_value.as_str(), Some(GUID_HIGH_PERFORMANCE));
    assert!(plan_action.reg_backup_path.is_none());
    assert_eq!(ledger_action_count(&paths), session.actions.len());

    let executor = TweaksRollbackExecutor {
        reg: &reg,
        power: &power,
    };
    let report = safety
        .rollback_action(plan_action.action_id, &executor)
        .expect("rollback PowerPlan");
    assert!(report.is_all_succeeded(), "report = {report:?}");
    assert_eq!(report.total_attempted, 1);
    assert_eq!(power.active_guid(), GUID_BALANCED);

    let stored = safety
        .list_sessions()
        .unwrap()
        .into_iter()
        .find(|s| s.session_id == session.session_id)
        .unwrap();
    let rolled = stored
        .actions
        .iter()
        .find(|a| a.action_id == plan_action.action_id)
        .unwrap();
    assert!(rolled.rolled_back);
}
