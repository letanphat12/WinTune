//! T06 — Kiểm thử tích hợp E2E: luồng người dùng hoàn chỉnh qua 6 module
//! (Dashboard/Health, Memory, Startup, Services, Tweaks+Power, Junk Cleaner)
//! + Safety (Audit Ledger trên đĩa, rollback từng action và theo session).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::Mutex;

use serde_json::Value;
use tempfile::TempDir;

use wintune_core::adapters::windows::cleaner::{
    clean_junk, scan_junk, BrowserProcessChecker, CategoryPaths, JunkCategoryId,
};
use wintune_core::adapters::windows::memory::{
    AutoCleanConfig, MemoryAutoCleaner, MemoryCleanResult, MemoryOptimizerProvider, ProcessMemInfo,
};
use wintune_core::adapters::windows::power::{
    PowerCfgProvider, PowerPlanInfo, GUID_BALANCED, GUID_HIGH_PERFORMANCE,
};
use wintune_core::adapters::windows::services::{
    safe_set_start_mode, ServiceItem, ServiceProvider, ServiceStartMode, ServiceStatus,
};
use wintune_core::adapters::windows::startup::{StartupItem, StartupProvider, StartupSource};
use wintune_core::adapters::windows::telemetry::TelemetrySnapshot;
use wintune_core::adapters::windows::tweaks::{
    apply_preset, RegValueData, RegistryValueProvider, TweakId, TweakPreset,
    TweaksRollbackExecutor,
};
use wintune_core::core::cancellation::CancellationToken;
use wintune_core::core::health::{compute_health_report, HealthGrade, QuickHealthInput};
use wintune_core::core::models::{ActionType, CoreError, ModuleId, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::safety::{
    ActionRecord, AuditLedger, NewAction, RegistryBackupProvider, RestorePointProvider,
    RestorePointResult, RollbackExecutor, SafetyManager,
};

// ============================================================================
// Mocks
// ============================================================================

struct MockTelemetry;

impl MockTelemetry {
    fn snapshot(&self, timestamp_ms: i64) -> TelemetrySnapshot {
        TelemetrySnapshot {
            timestamp_ms,
            ram_total_mb: 8192,
            ram_in_use_mb: 7700,
            ram_standby_mb: 300,
            ram_modified_mb: 60,
            ram_available_mb: 350,
            cpu_usage_pct: 92.0,
            cpu_freq_mhz: 2400,
            disk_read_kbps: 18_000,
            disk_write_kbps: 9_000,
            system_drive_free_gb: 6.5,
            process_count: 310,
            battery_percent: Some(41),
            is_charging: Some(false),
            power_plan_name: "High performance".to_string(),
        }
    }
}

#[derive(Default)]
struct MockMemory {
    clean_calls: Mutex<u32>,
}

impl MemoryOptimizerProvider for MockMemory {
    fn top_processes(
        &self,
        _limit: usize,
        _include_protected: bool,
    ) -> Result<Vec<ProcessMemInfo>, CoreError> {
        Ok(Vec::new())
    }

    fn optimize_memory(&self, purge_standby: bool) -> Result<MemoryCleanResult, CoreError> {
        *self.clean_calls.lock().unwrap() += 1;
        Ok(MemoryCleanResult {
            before_available_mb: 350,
            after_available_mb: 1650,
            freed_mb: 1300,
            trimmed_processes: 18,
            skipped_protected: 12,
            standby_purged: purge_standby,
            warnings: Vec::new(),
        })
    }
}

struct MockStartup {
    items: Mutex<Vec<StartupItem>>,
}

impl MockStartup {
    fn new() -> Self {
        let mk = |id: &str, name: &str, cmd: &str| StartupItem {
            id: id.to_string(),
            name: name.to_string(),
            command: cmd.to_string(),
            location: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Run".to_string(),
            source: StartupSource::RegistryHkcu,
            enabled: true,
            risk_level: RiskLevel::Safe,
            impact_note: "Tăng thời gian khởi động nhẹ".to_string(),
        };
        Self {
            items: Mutex::new(vec![
                mk("hkcu_run::Updater", "Updater", r"C:\Apps\updater.exe /bg"),
                mk("hkcu_run::ChatApp", "ChatApp", r"C:\Apps\chat.exe --minimized"),
            ]),
        }
    }

    fn is_enabled(&self, id: &str) -> bool {
        self.items
            .lock()
            .unwrap()
            .iter()
            .find(|i| i.id == id)
            .map(|i| i.enabled)
            .unwrap()
    }

    fn find_clone(&self, id: &str) -> Option<StartupItem> {
        self.items
            .lock()
            .unwrap()
            .iter()
            .find(|i| i.id == id)
            .cloned()
    }
}

impl StartupProvider for MockStartup {
    fn list_startup_items(&self) -> Result<Vec<StartupItem>, CoreError> {
        Ok(self.items.lock().unwrap().clone())
    }

    fn set_startup_enabled(&self, item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        let mut items = self.items.lock().unwrap();
        let entry = items
            .iter_mut()
            .find(|i| i.id == item.id)
            .ok_or_else(|| CoreError::Validation(format!("startup {} not found", item.id)))?;
        entry.enabled = enabled;
        Ok(())
    }
}

struct MockServices {
    items: Mutex<Vec<ServiceItem>>,
}

impl MockServices {
    fn new() -> Self {
        let mk = |name: &str, display: &str, mode: ServiceStartMode, protected: bool| ServiceItem {
            name: name.to_string(),
            display_name: display.to_string(),
            status: ServiceStatus::Running,
            start_mode: mode,
            risk_level: if protected {
                RiskLevel::Advanced
            } else {
                RiskLevel::Safe
            },
            protected,
            description: display.to_string(),
        };
        Self {
            items: Mutex::new(vec![
                mk(
                    "DiagTrack",
                    "Connected User Experiences and Telemetry",
                    ServiceStartMode::Automatic,
                    false,
                ),
                mk(
                    "WinDefend",
                    "Microsoft Defender Antivirus Service",
                    ServiceStartMode::Automatic,
                    true,
                ),
            ]),
        }
    }

    fn mode_of(&self, name: &str) -> ServiceStartMode {
        self.items
            .lock()
            .unwrap()
            .iter()
            .find(|s| s.name == name)
            .unwrap()
            .start_mode
    }
}

impl ServiceProvider for MockServices {
    fn list_services(&self) -> Result<Vec<ServiceItem>, CoreError> {
        Ok(self.items.lock().unwrap().clone())
    }

    fn set_start_mode(&self, name: &str, mode: ServiceStartMode) -> Result<(), CoreError> {
        let mut items = self.items.lock().unwrap();
        let svc = items
            .iter_mut()
            .find(|s| s.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| CoreError::Validation(format!("service {name} not found")))?;
        svc.start_mode = mode;
        Ok(())
    }
}

#[derive(Default)]
struct MockReg {
    values: Mutex<HashMap<String, RegValueData>>,
}

impl MockReg {
    fn with_initial() -> Self {
        let reg = Self::default();
        reg.values
            .lock()
            .unwrap()
            .insert("menushowdelay".into(), RegValueData::String("400".into()));
        reg
    }

    fn get(&self, name: &str) -> RegValueData {
        self.values
            .lock()
            .unwrap()
            .get(&name.to_ascii_lowercase())
            .cloned()
            .unwrap_or(RegValueData::Absent)
    }

    fn get_str(&self, name: &str) -> Option<String> {
        match self.get(name) {
            RegValueData::String(s) => Some(s),
            RegValueData::Dword(d) => Some(d.to_string()),
            RegValueData::Absent => None,
        }
    }
}

impl RegistryValueProvider for MockReg {
    fn read_value(&self, _path: &str, name: &str) -> Result<RegValueData, CoreError> {
        Ok(self.get(name))
    }

    fn write_value(&self, _path: &str, name: &str, data: &RegValueData) -> Result<(), CoreError> {
        let mut map = self.values.lock().unwrap();
        match data {
            RegValueData::Absent => {
                map.remove(&name.to_ascii_lowercase());
            }
            other => {
                map.insert(name.to_ascii_lowercase(), other.clone());
            }
        }
        Ok(())
    }
}

struct MockPower {
    active: Mutex<String>,
}

impl MockPower {
    fn new() -> Self {
        Self {
            active: Mutex::new(GUID_HIGH_PERFORMANCE.to_string()),
        }
    }

    fn active(&self) -> String {
        self.active.lock().unwrap().clone()
    }
}

impl PowerCfgProvider for MockPower {
    fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError> {
        let active = self.active();
        Ok([
            (GUID_BALANCED, "Balanced"),
            (GUID_HIGH_PERFORMANCE, "High performance"),
        ]
        .iter()
        .map(|(g, n)| PowerPlanInfo {
            guid: g.to_string(),
            name: n.to_string(),
            is_active: active.eq_ignore_ascii_case(g),
        })
        .collect())
    }

    fn active_plan(&self) -> Result<PowerPlanInfo, CoreError> {
        let guid = self.active();
        Ok(PowerPlanInfo {
            name: if guid.eq_ignore_ascii_case(GUID_BALANCED) {
                "Balanced".to_string()
            } else {
                "High performance".to_string()
            },
            guid,
            is_active: true,
        })
    }

    fn set_active_plan(&self, guid: &str) -> Result<(), CoreError> {
        *self.active.lock().unwrap() = guid.to_string();
        Ok(())
    }

    fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError> {
        Ok(None)
    }
}

#[derive(Default)]
struct MockRestorePoint {
    calls: Mutex<u32>,
}

impl RestorePointProvider for MockRestorePoint {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        let mut c = self.calls.lock().unwrap();
        *c += 1;
        Ok(RestorePointResult {
            created: true,
            description: description.to_string(),
            warning: None,
            remediation: None,
        })
    }
}

struct MockRegBackup;

impl RegistryBackupProvider for MockRegBackup {
    fn export_key(&self, key: &str, dest: &Path) -> Result<(), CoreError> {
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(
            dest,
            format!("Windows Registry Editor Version 5.00\r\n\r\n[{key}]\r\n"),
        )?;
        Ok(())
    }

    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError> {
        assert!(reg_file.exists(), "missing backup reg file: {reg_file:?}");
        Ok(())
    }
}

struct NoBrowsers;

impl BrowserProcessChecker for NoBrowsers {
    fn running_browsers(&self) -> Vec<String> {
        Vec::new()
    }
}

// ============================================================================
// CompositeRollbackExecutor
// ============================================================================

struct CompositeRollbackExecutor<'a> {
    tweaks: TweaksRollbackExecutor<'a>,
    startup: &'a MockStartup,
    services: &'a MockServices,
}

impl<'a> CompositeRollbackExecutor<'a> {
    fn new(
        reg: &'a MockReg,
        power: &'a MockPower,
        startup: &'a MockStartup,
        services: &'a MockServices,
    ) -> Self {
        Self {
            tweaks: TweaksRollbackExecutor { reg, power },
            startup,
            services,
        }
    }

    fn parse_startup_before(v: &Value, fallback_id: &str) -> Result<(String, bool), CoreError> {
        let bad = |m: &str| CoreError::Validation(format!("startup before_value: {m}: {v}"));
        match v {
            Value::Object(map) => {
                let enabled = map
                    .get("enabled")
                    .and_then(Value::as_bool)
                    .ok_or_else(|| bad("thiếu enabled"))?;
                let id = map
                    .get("id")
                    .and_then(Value::as_str)
                    .or_else(|| {
                        map.get("item")
                            .and_then(|i| i.get("id"))
                            .and_then(Value::as_str)
                    })
                    .unwrap_or(fallback_id);
                Ok((id.to_string(), enabled))
            }
            Value::Bool(enabled) => Ok((fallback_id.to_string(), *enabled)),
            _ => Err(bad("định dạng không hỗ trợ")),
        }
    }

    fn parse_service_mode(v: &Value) -> Result<ServiceStartMode, CoreError> {
        let s = match v {
            Value::String(s) => s.as_str(),
            _ => {
                return Err(CoreError::Validation(format!(
                    "service start mode không hợp lệ: {v}"
                )))
            }
        };
        match s.to_ascii_lowercase().as_str() {
            "automatic" | "auto" => Ok(ServiceStartMode::Automatic),
            "manual" | "demand" => Ok(ServiceStartMode::Manual),
            "disabled" => Ok(ServiceStartMode::Disabled),
            _ => Err(CoreError::Validation(format!(
                "service start mode không hợp lệ: {s}"
            ))),
        }
    }
}

impl RollbackExecutor for CompositeRollbackExecutor<'_> {
    fn revert_action(&self, action: &ActionRecord) -> Result<(), CoreError> {
        match action.action_type {
            ActionType::RegistrySet | ActionType::RegistryDelete | ActionType::PowerPlan => {
                self.tweaks.revert_action(action)
            }
            ActionType::StartupToggle => {
                let (id, enabled) =
                    Self::parse_startup_before(&action.before_value, &action.target)?;
                let item = self.startup.find_clone(&id).ok_or_else(|| {
                    CoreError::Validation(format!("startup item {id} không tồn tại"))
                })?;
                self.startup.set_startup_enabled(&item, enabled)
            }
            ActionType::ServiceStartType => {
                let mode = Self::parse_service_mode(&action.before_value)?;
                safe_set_start_mode(self.services, &action.target, mode)
            }
            other => Err(CoreError::Validation(format!(
                "CompositeRollbackExecutor không hỗ trợ {other:?}"
            ))),
        }
    }
}

// ============================================================================
// Helpers
// ============================================================================

const JUNK_FILES: [(&str, usize); 3] = [
    ("setup_log_0001.tmp", 600),
    ("crashdump_cache.tmp", 700),
    ("~installer_part.dat", 800),
];

fn seed_windows_temp(dir: &Path) -> u64 {
    fs::create_dir_all(dir).unwrap();
    JUNK_FILES
        .iter()
        .map(|(name, size)| {
            fs::write(dir.join(name), vec![b'x'; *size]).unwrap();
            *size as u64
        })
        .sum()
}

fn all_junk_present(dir: &Path) -> bool {
    JUNK_FILES.iter().all(|(n, _)| dir.join(n).is_file())
}

// ============================================================================
// Test chính
// ============================================================================

#[test]
fn t06_full_e2e_user_journey_and_rollback() {
    let tmp = TempDir::new().unwrap();
    let paths = AppPaths::from_root(tmp.path().to_path_buf());
    paths.ensure_dirs().unwrap();

    let windows_temp = tmp.path().join("fake_os").join("Windows").join("Temp");
    let junk_bytes = seed_windows_temp(&windows_temp);
    assert!(junk_bytes > 1024, "3 file rác phải tổng > 1KB");

    let telemetry = MockTelemetry;
    let memory = MockMemory::default();
    let startup = MockStartup::new();
    let services = MockServices::new();
    let reg = MockReg::with_initial();
    let power = MockPower::new();

    assert_eq!(power.active(), GUID_HIGH_PERFORMANCE);
    assert_eq!(reg.get_str("MenuShowDelay").as_deref(), Some("400"));
    assert_eq!(reg.get("EnableTransparency"), RegValueData::Absent);

    let safety = SafetyManager::new(paths.clone(), MockRegBackup, MockRestorePoint::default());
    let cancel = CancellationToken::new();
    let browsers = NoBrowsers;

    // Bước 1: Dashboard Quick Health Scan (Dry-run)
    let cat_paths = CategoryPaths {
        windows_temp: vec![windows_temp.clone()],
        ..Default::default()
    };
    let scan_items = scan_junk(&cat_paths, &browsers, &cancel).expect("scan_junk");
    let temp_item = scan_items
        .iter()
        .find(|i| i.category == JunkCategoryId::WindowsTemp)
        .unwrap();
    assert_eq!(temp_item.file_count, 3);
    assert!(all_junk_present(&windows_temp), "scan là dry-run: file rác phải còn nguyên");

    let startup_items = startup.list_startup_items().unwrap();
    assert_eq!(startup_items.len(), 2);
    assert!(startup_items.iter().all(|i| i.enabled));

    let snap_heavy = telemetry.snapshot(1_000);
    let report = compute_health_report(&QuickHealthInput {
        telemetry: snap_heavy.clone(),
        junk_bytes,
        enabled_startup_count: startup_items.iter().filter(|i| i.enabled).count(),
    });
    assert!(report.score < 90, "máy nặng thì score phải < 90, thực tế {}", report.score);
    assert!(!report.issues.is_empty());
    assert!(!matches!(report.grade, HealthGrade::Excellent));

    // Bước 2: Memory Optimizer & AutoCleaner
    let cfg = AutoCleanConfig {
        enabled: true,
        threshold_free_pct: 15.0,
        threshold_free_mb: 1024,
        cooldown_secs: 300,
    };
    let mut auto = MemoryAutoCleaner::new(cfg);

    let first = auto
        .maybe_clean(&memory, &snap_heavy, 1_000)
        .expect("maybe_clean #1");
    assert!(first.is_some(), "RAM trống dưới ngưỡng thì phải dọn");
    assert_eq!(*memory.clean_calls.lock().unwrap(), 1);

    let snap_again = telemetry.snapshot(1_050);
    let second = auto
        .maybe_clean(&memory, &snap_again, 1_050)
        .expect("maybe_clean #2");
    assert!(second.is_none(), "trong cooldown phải trả Ok(None)");
    assert_eq!(*memory.clean_calls.lock().unwrap(), 1);

    // Bước 3: Startup & Services Safety
    let denied = safe_set_start_mode(&services, "WinDefend", ServiceStartMode::Disabled);
    assert!(
        matches!(denied, Err(CoreError::PermissionDenied(_))),
        "WinDefend là service được bảo vệ, phải bị chặn"
    );
    assert_eq!(services.mode_of("WinDefend"), ServiceStartMode::Automatic);

    let s1 = safety
        .begin_session("Startup & Service Tune", false)
        .expect("begin session 1");

    let target_item = startup_items[0].clone();
    startup.set_startup_enabled(&target_item, false).unwrap();
    assert!(!startup.is_enabled(&target_item.id));
    let startup_action = safety
        .record_action(
            s1.session_id,
            NewAction {
                module: ModuleId::StartupServices,
                target: target_item.id.clone(),
                action_type: ActionType::StartupToggle,
                risk_level: RiskLevel::Safe,
                description: format!("Tắt khởi động cùng Windows: {}", target_item.name),
                before_value: serde_json::json!({ "id": target_item.id, "enabled": true }),
                after_value: serde_json::json!({ "id": target_item.id, "enabled": false }),
                reg_backup_path: None,
            },
        )
        .expect("record startup action");

    safe_set_start_mode(&services, "DiagTrack", ServiceStartMode::Disabled).expect("DiagTrack");
    assert_eq!(services.mode_of("DiagTrack"), ServiceStartMode::Disabled);
    let diag_action = safety
        .record_action(
            s1.session_id,
            NewAction {
                module: ModuleId::StartupServices,
                target: "DiagTrack".to_string(),
                action_type: ActionType::ServiceStartType,
                risk_level: RiskLevel::Safe,
                description: "DiagTrack: Automatic -> Disabled".to_string(),
                before_value: serde_json::json!("Automatic"),
                after_value: serde_json::json!("Disabled"),
                reg_backup_path: None,
            },
        )
        .expect("record DiagTrack action");

    // Bước 4: Tweaks Preset + Junk Cleaner
    let (preset_session, preset_summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::OfficeSmooth, true).expect("apply_preset");
    assert!(preset_summary.is_success());
    assert!(preset_session.restore_point_created);
    assert_eq!(power.active(), GUID_BALANCED);
    assert_eq!(reg.get_str("MenuShowDelay").as_deref(), Some("80"));
    let _ = TweakId::MenuShowDelay;

    let clean = clean_junk(&scan_items, &[JunkCategoryId::WindowsTemp], &cancel).expect("clean_junk");
    assert_eq!(clean.deleted_files, 3);
    assert!(JUNK_FILES.iter().all(|(n, _)| !windows_temp.join(n).exists()));
    assert!(windows_temp.is_dir(), "thư mục gốc windows_temp phải được giữ lại");

    // Bước 5: Audit Ledger trên đĩa & Rollback
    let ledger_path = paths.audit_ledger_path();
    assert!(ledger_path.is_file());
    let ledger = AuditLedger::load_or_empty(&ledger_path).expect("load ledger");
    assert_eq!(ledger.sessions.len(), 2, "phải có đúng 2 session");

    let sess1 = ledger
        .sessions
        .iter()
        .find(|s| s.session_id == s1.session_id)
        .expect("session 1 trong ledger");
    let sess2 = ledger
        .sessions
        .iter()
        .find(|s| s.session_id == preset_session.session_id)
        .expect("session 2 trong ledger");
    assert_eq!(sess1.actions.len(), 2);
    assert!(!sess1.restore_point_created);
    assert!(sess2.restore_point_created);
    assert_eq!(sess2.actions.len(), 4);
    assert!(sess1.actions.iter().any(|a| a.action_id == startup_action.action_id));
    assert!(sess1.actions.iter().any(|a| a.action_id == diag_action.action_id));

    let exec = CompositeRollbackExecutor::new(&reg, &power, &startup, &services);

    // Rollback 1 click: hoàn tác riêng DiagTrack
    let one = safety
        .rollback_action(diag_action.action_id, &exec)
        .expect("rollback_action");
    assert!(one.is_all_succeeded());
    assert_eq!(services.mode_of("DiagTrack"), ServiceStartMode::Automatic);
    assert!(!startup.is_enabled(&target_item.id));

    // Rollback session 1 (DiagTrack đã hoàn tác nên skipped/idempotent)
    let r1 = safety
        .rollback_session(s1.session_id, &exec)
        .expect("rollback session 1");
    assert!(r1.is_all_succeeded(), "rollback session 1 thất bại: {r1:?}");
    assert_eq!(r1.total_attempted, 1);
    assert!(startup.is_enabled(&target_item.id));
    assert_eq!(services.mode_of("DiagTrack"), ServiceStartMode::Automatic);
    assert_eq!(services.mode_of("WinDefend"), ServiceStartMode::Automatic);

    // Rollback session 2 (Tweaks + PowerPlan)
    let r2 = safety
        .rollback_session(preset_session.session_id, &exec)
        .expect("rollback session 2");
    assert!(r2.is_all_succeeded(), "rollback session 2 thất bại: {r2:?}");
    assert_eq!(power.active(), GUID_HIGH_PERFORMANCE);
    assert_eq!(reg.get_str("MenuShowDelay").as_deref(), Some("400"));
    assert_eq!(reg.get("EnableTransparency"), RegValueData::Absent);
}
