//! T05-C — Kiểm thử toàn diện `tweaks.rs` + `power.rs` + `SafetyManager`
//! bằng mock hoàn toàn (không chạm Registry / powercfg / System Restore thật).

use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::Path;
use std::sync::{Mutex, RwLock};

use tempfile::TempDir;

use wintune_core::adapters::windows::power::{
    PowerCfgProvider, PowerPlanInfo, GUID_BALANCED, GUID_HIGH_PERFORMANCE,
    GUID_ULTIMATE_PERFORMANCE,
};
use wintune_core::adapters::windows::tweaks::{
    apply_preset, apply_tweak, list_tweaks, parse_gpu_preferences_query, parse_reg_query_output,
    remove_app_gpu_preference, set_app_gpu_preference, validate_exe_path, GpuPreferenceMode,
    RegValueData, RegistryValueProvider, TweakId, TweakPreset, TweaksRollbackExecutor,
};
use wintune_core::core::models::{CoreError, RiskLevel};
use wintune_core::core::paths::AppPaths;
use wintune_core::safety::{
    RegistryBackupProvider, RestorePointProvider, RestorePointResult, SafetyManager,
};

const V_MENU_SHOW_DELAY: &str = "MenuShowDelay";
const V_GAME_DVR: &str = "GameDVR_Enabled";
const V_TRANSPARENCY: &str = "EnableTransparency";
const V_BACKGROUND_APPS: &str = "GlobalUserDisabled";
const V_HAGS: &str = "HwSchMode";

fn norm(name: &str) -> String {
    name.to_ascii_lowercase()
}

#[derive(Default)]
struct MockReg {
    values: Mutex<HashMap<String, RegValueData>>,
    fail_on: Mutex<HashSet<String>>,
}

impl MockReg {
    fn new() -> Self {
        Self::default()
    }

    fn seed(&self, name: &str, data: RegValueData) {
        self.values.lock().unwrap().insert(norm(name), data);
    }

    fn fail_writes_to(&self, name: &str) {
        self.fail_on.lock().unwrap().insert(norm(name));
    }

    fn get(&self, name: &str) -> RegValueData {
        self.values
            .lock()
            .unwrap()
            .get(&norm(name))
            .cloned()
            .unwrap_or(RegValueData::Absent)
    }

    fn snapshot(&self) -> HashMap<String, RegValueData> {
        self.values.lock().unwrap().clone()
    }

    fn check_fail(&self, key_path: &str, name: &str) -> Result<(), CoreError> {
        if self.fail_on.lock().unwrap().contains(&norm(name)) {
            return Err(CoreError::PermissionDenied(format!(
                "mock: access denied writing {key_path}\\{name}"
            )));
        }
        Ok(())
    }
}

impl RegistryValueProvider for MockReg {
    fn read_value(&self, _key_path: &str, value_name: &str) -> Result<RegValueData, CoreError> {
        Ok(self.get(value_name))
    }

    fn write_value(
        &self,
        key_path: &str,
        value_name: &str,
        data: &RegValueData,
    ) -> Result<(), CoreError> {
        self.check_fail(key_path, value_name)?;
        let mut map = self.values.lock().unwrap();
        match data {
            RegValueData::Absent => {
                map.remove(&norm(value_name));
            }
            other => {
                map.insert(norm(value_name), other.clone());
            }
        }
        Ok(())
    }
}

struct PowerState {
    active: String,
    ultimate_supported: bool,
    ultimate_installed: bool,
}

struct MockPower {
    state: RwLock<PowerState>,
}

impl MockPower {
    fn new(active: &str, ultimate_supported: bool) -> Self {
        Self {
            state: RwLock::new(PowerState {
                active: active.to_string(),
                ultimate_supported,
                ultimate_installed: false,
            }),
        }
    }

    fn active_guid(&self) -> String {
        self.state.read().unwrap().active.clone()
    }

    fn known_guids(st: &PowerState) -> Vec<(&'static str, &'static str)> {
        let mut v = vec![
            (GUID_BALANCED, "Balanced"),
            (GUID_HIGH_PERFORMANCE, "High performance"),
        ];
        if st.ultimate_installed {
            v.push((GUID_ULTIMATE_PERFORMANCE, "Ultimate Performance"));
        }
        v
    }
}

impl PowerCfgProvider for MockPower {
    fn list_plans(&self) -> Result<Vec<PowerPlanInfo>, CoreError> {
        let st = self.state.read().unwrap();
        Ok(Self::known_guids(&st)
            .into_iter()
            .map(|(g, n)| PowerPlanInfo {
                guid: g.to_string(),
                name: n.to_string(),
                is_active: g.eq_ignore_ascii_case(&st.active),
            })
            .collect())
    }

    fn active_plan(&self) -> Result<PowerPlanInfo, CoreError> {
        let st = self.state.read().unwrap();
        let name = Self::known_guids(&st)
            .into_iter()
            .find(|(g, _)| g.eq_ignore_ascii_case(&st.active))
            .map(|(_, n)| n.to_string())
            .unwrap_or_else(|| "Custom".to_string());
        Ok(PowerPlanInfo {
            guid: st.active.clone(),
            name,
            is_active: true,
        })
    }

    fn set_active_plan(&self, guid: &str) -> Result<(), CoreError> {
        let mut st = self.state.write().unwrap();
        let known = Self::known_guids(&st)
            .iter()
            .any(|(g, _)| g.eq_ignore_ascii_case(guid));
        if !known {
            return Err(CoreError::Validation(format!(
                "mock: power plan {guid} not found"
            )));
        }
        st.active = guid.to_string();
        Ok(())
    }

    fn ensure_ultimate_performance(&self) -> Result<Option<String>, CoreError> {
        let mut st = self.state.write().unwrap();
        if st.ultimate_supported {
            st.ultimate_installed = true;
            Ok(Some(GUID_ULTIMATE_PERFORMANCE.to_string()))
        } else {
            Ok(None)
        }
    }
}

struct MockRegBackup;

impl RegistryBackupProvider for MockRegBackup {
    fn export_key(&self, key_path: &str, dest_file: &Path) -> Result<(), CoreError> {
        if let Some(parent) = dest_file.parent() {
            fs::create_dir_all(parent).expect("mock: create backup dir");
        }
        let content = format!(
            "Windows Registry Editor Version 5.00\r\n\r\n[{key_path}]\r\n; mock export\r\n"
        );
        fs::write(dest_file, content).expect("mock: write .reg");
        Ok(())
    }

    fn import_file(&self, reg_file: &Path) -> Result<(), CoreError> {
        assert!(reg_file.exists(), "mock: import of missing .reg file");
        Ok(())
    }
}

struct MockRestorePoint;

impl RestorePointProvider for MockRestorePoint {
    fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
        Ok(RestorePointResult {
            created: true,
            description: description.to_string(),
            warning: None,
            remediation: None,
        })
    }
}

fn make_safety() -> (TempDir, SafetyManager<MockRegBackup, MockRestorePoint>) {
    let dir = tempfile::tempdir().expect("tempdir");
    let paths = AppPaths::from_root(dir.path().to_path_buf());
    paths.ensure_dirs().unwrap();
    let safety = SafetyManager::new(paths, MockRegBackup, MockRestorePoint);
    (dir, safety)
}

fn find_item_applied(reg: &MockReg, id: TweakId) -> bool {
    list_tweaks(reg)
        .into_iter()
        .find(|t| t.id == id)
        .unwrap_or_else(|| panic!("tweak {id:?} missing from list_tweaks"))
        .applied
}

#[test]
fn t05_parse_reg_query_output_sz_dword_absent() {
    let sz = "\r\nHKEY_CURRENT_USER\\Control Panel\\Desktop\r\n    MenuShowDelay    REG_SZ    400\r\n\r\n";
    assert_eq!(
        parse_reg_query_output(sz, "MenuShowDelay"),
        RegValueData::String("400".to_string())
    );

    let dword0 = "\r\nHKEY_CURRENT_USER\\System\\GameConfigStore\r\n    GameDVR_Enabled    REG_DWORD    0x0\r\n\r\n";
    assert_eq!(
        parse_reg_query_output(dword0, "GameDVR_Enabled"),
        RegValueData::Dword(0)
    );

    let dword2 = "\r\nHKEY_LOCAL_MACHINE\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers\r\n    HwSchMode    REG_DWORD    0x2\r\n\r\n";
    assert_eq!(
        parse_reg_query_output(dword2, "HwSchMode"),
        RegValueData::Dword(2)
    );

    assert_eq!(
        parse_reg_query_output(dword2, "SomethingElse"),
        RegValueData::Absent
    );
    assert_eq!(parse_reg_query_output("", "MenuShowDelay"), RegValueData::Absent);
    assert_eq!(
        parse_reg_query_output(
            "ERROR: The system was unable to find the specified registry key or value.\r\n",
            "MenuShowDelay"
        ),
        RegValueData::Absent
    );
}

#[test]
fn t05_apply_tweak_safe_and_moderate() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    reg.seed(V_GAME_DVR, RegValueData::Dword(1));

    let items = list_tweaks(&reg);
    let menu = items.iter().find(|t| t.id == TweakId::MenuShowDelay).unwrap();
    assert_eq!(menu.risk_level, RiskLevel::Safe);
    assert!(!menu.applied);
    let dvr = items.iter().find(|t| t.id == TweakId::DisableGameDvr).unwrap();
    assert_eq!(dvr.risk_level, RiskLevel::Moderate);
    assert!(!dvr.applied);

    let session = safety.begin_session("T05 apply_tweak", false).unwrap();

    apply_tweak(&reg, &safety, session.session_id, TweakId::MenuShowDelay, true)
        .expect("apply MenuShowDelay");
    assert_eq!(
        reg.get(V_MENU_SHOW_DELAY),
        RegValueData::String("80".to_string())
    );

    let rec_mod = apply_tweak(
        &reg,
        &safety,
        session.session_id,
        TweakId::DisableGameDvr,
        true,
    )
    .expect("apply DisableGameDvr");
    assert_eq!(reg.get(V_GAME_DVR), RegValueData::Dword(0));
    let backup = rec_mod
        .reg_backup_path
        .as_ref()
        .expect("Moderate tweak must produce reg_backup_path");
    assert!(
        backup.exists(),
        "backup .reg file must exist on disk: {backup:?}"
    );

    assert!(find_item_applied(&reg, TweakId::MenuShowDelay));
    assert!(find_item_applied(&reg, TweakId::DisableGameDvr));
}

#[test]
fn t05_apply_preset_office_smooth() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    let power = MockPower::new(GUID_HIGH_PERFORMANCE, true);

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::OfficeSmooth, true)
            .expect("OfficeSmooth must succeed");

    assert_eq!(power.active_guid(), GUID_BALANCED);
    assert_eq!(
        reg.get(V_MENU_SHOW_DELAY),
        RegValueData::String("80".to_string())
    );
    assert_eq!(reg.get(V_TRANSPARENCY), RegValueData::Dword(0));
    assert_eq!(reg.get(V_BACKGROUND_APPS), RegValueData::Dword(1));

    assert!(summary.is_success(), "summary must be success");
    assert!(session.restore_point_created);
    assert_eq!(session.actions.len(), 4);
}

#[test]
fn t05_apply_preset_gaming_heavy_partial_failure_and_fallback() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    reg.seed(V_GAME_DVR, RegValueData::Dword(1));
    reg.fail_writes_to(V_HAGS);
    let power = MockPower::new(GUID_BALANCED, false);

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::GamingHeavy, true)
            .expect("GamingHeavy must not abort on a single tweak failure");

    assert_eq!(power.active_guid(), GUID_HIGH_PERFORMANCE);

    assert_eq!(reg.get(V_HAGS), RegValueData::Absent);
    assert!(!find_item_applied(&reg, TweakId::EnableHags));

    assert_eq!(reg.get(V_GAME_DVR), RegValueData::Dword(0));
    assert!(find_item_applied(&reg, TweakId::DisableGameDvr));

    assert!(summary.succeeded >= 4, "succeeded = {}", summary.succeeded);
    assert_eq!(summary.failed, 1);
    assert!(!summary.is_success());

    assert!(session.restore_point_created);
    assert_eq!(
        session.actions.len(),
        summary.succeeded as usize,
        "session must record every successful step"
    );
}

#[test]
fn t05_apply_preset_windows_default_resets_everything() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    let power = MockPower::new(GUID_BALANCED, true);

    apply_preset(&reg, &power, &safety, TweakPreset::GamingHeavy, false).unwrap();
    apply_preset(&reg, &power, &safety, TweakPreset::OfficeSmooth, false).unwrap();
    assert!(list_tweaks(&reg).iter().any(|t| t.applied));

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::WindowsDefault, false)
            .expect("WindowsDefault must succeed");

    assert!(summary.is_success());
    assert!(!session.restore_point_created);
    assert_eq!(power.active_guid(), GUID_BALANCED);

    let items = list_tweaks(&reg);
    assert_eq!(items.len(), 21, "expected exactly 21 tweaks");
    for t in &items {
        assert!(!t.applied, "tweak {:?} still applied after WindowsDefault", t.id);
    }
}

#[test]
fn t05_nvidia_telemetry_apply_and_rollback() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    let power = MockPower::new(GUID_BALANCED, false);
    reg.seed("OptInOrOutPreference", RegValueData::Dword(1));

    let session = safety.begin_session("T05 NVTelemetry", false).unwrap();
    let action = apply_tweak(
        &reg,
        &safety,
        session.session_id,
        TweakId::DisableNvidiaTelemetry,
        true,
    )
    .expect("apply DisableNvidiaTelemetry");

    assert_eq!(reg.get("OptInOrOutPreference"), RegValueData::Dword(0));
    assert!(find_item_applied(&reg, TweakId::DisableNvidiaTelemetry));

    let executor = TweaksRollbackExecutor {
        reg: &reg,
        power: &power,
    };
    let report = safety
        .rollback_action(action.action_id, &executor)
        .expect("rollback nv telemetry");
    assert!(report.is_all_succeeded());
    assert_eq!(reg.get("OptInOrOutPreference"), RegValueData::Dword(1));
    assert!(!find_item_applied(&reg, TweakId::DisableNvidiaTelemetry));
}

#[test]
fn t05_per_app_gpu_preference_parse_validate_apply_and_rollback() {
    let sample = "\r\nHKEY_CURRENT_USER\\Software\\Microsoft\\DirectX\\UserGpuPreferences\r\n    DirectXUserGlobalSettings    REG_SZ    VRROptimizeEnable=0;\r\n    C:\\Games\\Valorant.exe    REG_SZ    GpuPreference=2;\r\n    C:\\Apps\\Note.exe    REG_SZ    GpuPreference=1;\r\n    D:\\Tools\\Default.exe    REG_SZ    GpuPreference=0;\r\n";
    let parsed = parse_gpu_preferences_query(sample);
    assert_eq!(parsed.len(), 3);
    assert_eq!(parsed[0].exe_path, r"C:\Apps\Note.exe");
    assert_eq!(parsed[0].preference, GpuPreferenceMode::PowerSaving);
    assert_eq!(parsed[1].exe_path, r"C:\Games\Valorant.exe");
    assert_eq!(parsed[1].preference, GpuPreferenceMode::HighPerformance);
    assert_eq!(parsed[2].preference, GpuPreferenceMode::SystemDefault);

    assert!(validate_exe_path("").is_err());
    assert!(validate_exe_path("C:\\Games\\not_exe.txt").is_err());
    assert_eq!(
        validate_exe_path("  \"C:\\Games\\Game.EXE\"  ").unwrap(),
        r"C:\Games\Game.EXE"
    );

    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    let power = MockPower::new(GUID_BALANCED, false);
    let session = safety.begin_session("T05 Per-App GPU", false).unwrap();

    let exe = r"C:\Games\Cyberpunk.exe";
    let set_action = set_app_gpu_preference(
        &reg,
        &safety,
        session.session_id,
        exe,
        GpuPreferenceMode::HighPerformance,
    )
    .expect("set gpu pref");
    assert_eq!(
        reg.get(exe),
        RegValueData::String("GpuPreference=2;".to_string())
    );

    let del_action =
        remove_app_gpu_preference(&reg, &safety, session.session_id, exe).expect("remove gpu pref");
    assert_eq!(reg.get(exe), RegValueData::Absent);

    let executor = TweaksRollbackExecutor {
        reg: &reg,
        power: &power,
    };
    let r1 = safety
        .rollback_action(del_action.action_id, &executor)
        .expect("undo remove");
    assert!(r1.is_all_succeeded());
    assert_eq!(
        reg.get(exe),
        RegValueData::String("GpuPreference=2;".to_string())
    );

    let r2 = safety
        .rollback_action(set_action.action_id, &executor)
        .expect("undo set");
    assert!(r2.is_all_succeeded());
    assert_eq!(reg.get(exe), RegValueData::Absent);
}

#[test]
fn t05_rollback_session_restores_initial_state() {
    let (_dir, safety) = make_safety();
    let reg = MockReg::new();
    reg.seed(V_MENU_SHOW_DELAY, RegValueData::String("400".to_string()));
    reg.seed(V_GAME_DVR, RegValueData::Dword(1));
    let power = MockPower::new(GUID_HIGH_PERFORMANCE, false);

    let initial_reg = reg.snapshot();
    let initial_power = power.active_guid();

    let (session, summary) =
        apply_preset(&reg, &power, &safety, TweakPreset::OfficeSmooth, true).unwrap();
    assert!(summary.is_success());
    assert_eq!(session.actions.len(), 4);
    assert_ne!(reg.snapshot(), initial_reg, "preset must change registry");
    assert_eq!(power.active_guid(), GUID_BALANCED);

    let executor = TweaksRollbackExecutor {
        reg: &reg,
        power: &power,
    };
    let report = safety
        .rollback_session(session.session_id, &executor)
        .expect("rollback_session");

    assert!(report.is_all_succeeded(), "rollback failed: {report:?}");
    assert_eq!(report.total_attempted, 4);
    assert_eq!(report.succeeded, 4);
    assert!(report.failed.is_empty());

    assert_eq!(reg.snapshot(), initial_reg);
    assert_eq!(
        reg.get(V_MENU_SHOW_DELAY),
        RegValueData::String("400".to_string())
    );
    assert_eq!(reg.get(V_TRANSPARENCY), RegValueData::Absent);
    assert_eq!(reg.get(V_BACKGROUND_APPS), RegValueData::Absent);

    assert_eq!(power.active_guid(), initial_power);
}

#[test]
fn t05_moderate_tweak_succeeds_when_parent_key_missing_on_export() {
    struct MissingKeyRegBackup;
    impl RegistryBackupProvider for MissingKeyRegBackup {
        fn export_key(&self, _key_path: &str, _dest_reg_file: &Path) -> Result<(), CoreError> {
            Err(CoreError::Win32 {
                api: "reg.exe export".to_string(),
                code: 1,
                message: "ERROR: The system was unable to find the specified registry key or value."
                    .to_string(),
            })
        }

        fn import_file(&self, _reg_file: &Path) -> Result<(), CoreError> {
            Ok(())
        }
    }

    struct OkRp;
    impl RestorePointProvider for OkRp {
        fn create_restore_point(&self, description: &str) -> Result<RestorePointResult, CoreError> {
            Ok(RestorePointResult::success(description))
        }
    }

    let dir = TempDir::new().unwrap();
    let paths = AppPaths::from_root(dir.path().to_path_buf());
    paths.ensure_dirs().unwrap();
    let safety = SafetyManager::new(paths, MissingKeyRegBackup, OkRp);
    let reg = MockReg::new();
    let power = MockPower::new(GUID_BALANCED, false);

    let session = safety.begin_session("T05 MissingKey", false).unwrap();
    let action = apply_tweak(
        &reg,
        &safety,
        session.session_id,
        TweakId::DisableUsbSelectiveSuspend,
        true,
    )
    .expect("apply_tweak must tolerate missing parent key on export");

    assert!(action.reg_backup_path.is_none());
    assert_eq!(reg.get("DisableSelectiveSuspend"), RegValueData::Dword(1));

    let executor = TweaksRollbackExecutor {
        reg: &reg,
        power: &power,
    };
    let report = safety
        .rollback_action(action.action_id, &executor)
        .expect("rollback must succeed via executor");
    assert!(report.is_all_succeeded());
    assert_eq!(reg.get("DisableSelectiveSuspend"), RegValueData::Absent);
}
