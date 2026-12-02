//! Tinh chỉnh giao diện/độ trễ qua Registry, Preset 1 chạm và RollbackExecutor.

use std::process::{Command, Output};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapters::windows::power::{PowerCfgProvider, GUID_BALANCED, GUID_HIGH_PERFORMANCE};
use crate::core::models::{ActionType, CoreError, ModuleId, OperationSummary, RiskLevel};
use crate::safety::{
    ActionRecord, NewAction, RegistryBackupProvider, RestorePointProvider, RollbackExecutor,
    SafetyManager, SessionRecord,
};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Registry value provider
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RegValueData {
    Dword(u32),
    String(String),
    Absent,
}

pub trait RegistryValueProvider: Send + Sync {
    fn read_value(&self, hive_key: &str, value_name: &str) -> Result<RegValueData, CoreError>;
    fn write_value(
        &self,
        hive_key: &str,
        value_name: &str,
        value: &RegValueData,
    ) -> Result<(), CoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsRegistryValueProvider;

impl WindowsRegistryValueProvider {
    pub fn new() -> Self {
        Self
    }
}

fn run_reg(args: &[&str]) -> Result<Output, CoreError> {
    let mut cmd = Command::new("reg.exe");
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd.output()?)
}

fn reg_failure(op: &str, key: &str, value_name: &str, out: &Output) -> CoreError {
    let stderr = String::from_utf8_lossy(&out.stderr);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let detail = if !stderr.trim().is_empty() {
        stderr.trim().to_string()
    } else {
        stdout.trim().to_string()
    };
    let lower = detail.to_ascii_lowercase();
    if lower.contains("access is denied") || lower.contains("denied") {
        return CoreError::PermissionDenied(format!(
            "Thiếu quyền Administrator để {op} {key}\\{value_name}: {detail}"
        ));
    }
    CoreError::Win32 {
        api: format!("reg.exe {op}"),
        code: out.status.code().unwrap_or(1) as u32,
        message: format!("{key}\\{value_name}: {detail}"),
    }
}

pub fn parse_reg_query_output(stdout: &str, value_name: &str) -> RegValueData {
    for line in stdout.lines() {
        let Some(rest) = line.trim().strip_prefix(value_name) else {
            continue;
        };
        if !rest.starts_with(char::is_whitespace) {
            continue;
        }
        let rest = rest.trim_start();
        let (ty, data) = rest
            .split_once(char::is_whitespace)
            .map_or((rest, ""), |(t, d)| (t, d.trim()));
        return match ty {
            "REG_DWORD" => data
                .strip_prefix("0x")
                .or_else(|| data.strip_prefix("0X"))
                .and_then(|hex| u32::from_str_radix(hex, 16).ok())
                .map_or(RegValueData::Absent, RegValueData::Dword),
            "REG_SZ" | "REG_EXPAND_SZ" => RegValueData::String(data.to_string()),
            _ => RegValueData::Absent,
        };
    }
    RegValueData::Absent
}

impl RegistryValueProvider for WindowsRegistryValueProvider {
    fn read_value(&self, hive_key: &str, value_name: &str) -> Result<RegValueData, CoreError> {
        let out = run_reg(&["query", hive_key, "/v", value_name])?;
        if !out.status.success() {
            return Ok(RegValueData::Absent);
        }
        Ok(parse_reg_query_output(
            &String::from_utf8_lossy(&out.stdout),
            value_name,
        ))
    }

    fn write_value(
        &self,
        hive_key: &str,
        value_name: &str,
        value: &RegValueData,
    ) -> Result<(), CoreError> {
        match value {
            RegValueData::Absent => {
                let out = run_reg(&["delete", hive_key, "/v", value_name, "/f"])?;
                if out.status.success()
                    || self.read_value(hive_key, value_name)? == RegValueData::Absent
                {
                    Ok(())
                } else {
                    Err(reg_failure("delete", hive_key, value_name, &out))
                }
            }
            RegValueData::Dword(v) => {
                let data = v.to_string();
                let out = run_reg(&[
                    "add", hive_key, "/v", value_name, "/t", "REG_DWORD", "/d", &data, "/f",
                ])?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(reg_failure("add", hive_key, value_name, &out))
                }
            }
            RegValueData::String(s) => {
                let out = run_reg(&[
                    "add", hive_key, "/v", value_name, "/t", "REG_SZ", "/d", s, "/f",
                ])?;
                if out.status.success() {
                    Ok(())
                } else {
                    Err(reg_failure("add", hive_key, value_name, &out))
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Danh mục tinh chỉnh & Preset
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TweakId {
    MenuShowDelay,
    DisableTransparency,
    ReduceAnimations,
    DisableBackgroundApps,
    DisableGameDvr,
    EnableHags,
    DisableNvidiaTelemetry,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TweakItem {
    pub id: TweakId,
    pub name: String,
    pub description: String,
    pub risk_level: RiskLevel,
    pub registry_key: String,
    pub value_name: String,
    pub requires_admin: bool,
    pub requires_reboot: bool,
    pub applied: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TweakPreset {
    OfficeSmooth,
    GamingHeavy,
    WindowsDefault,
}

impl TweakPreset {
    pub fn title_vi(self) -> &'static str {
        match self {
            TweakPreset::OfficeSmooth => "Preset: Laptop Văn Phòng (Mượt + Mát)",
            TweakPreset::GamingHeavy => "Preset: Gaming / Đa nhiệm nặng",
            TweakPreset::WindowsDefault => "Preset: Mặc định Windows",
        }
    }

    pub fn tweaks(self) -> &'static [TweakId] {
        match self {
            TweakPreset::OfficeSmooth => &[
                TweakId::MenuShowDelay,
                TweakId::DisableTransparency,
                TweakId::DisableBackgroundApps,
            ],
            TweakPreset::GamingHeavy => &[
                TweakId::MenuShowDelay,
                TweakId::DisableTransparency,
                TweakId::ReduceAnimations,
                TweakId::DisableGameDvr,
                TweakId::EnableHags,
            ],
            TweakPreset::WindowsDefault => &TweakId::ALL,
        }
    }
}

#[derive(Clone, Copy)]
enum Val {
    Sz(&'static str),
    Dw(u32),
}

impl Val {
    fn data(self) -> RegValueData {
        match self {
            Val::Sz(s) => RegValueData::String(s.to_string()),
            Val::Dw(v) => RegValueData::Dword(v),
        }
    }
}

struct Spec {
    name: &'static str,
    description: &'static str,
    key: &'static str,
    value_name: &'static str,
    on: Val,
    off: Val,
    risk: RiskLevel,
    admin: bool,
    reboot: bool,
}

impl TweakId {
    pub const ALL: [TweakId; 7] = [
        TweakId::MenuShowDelay,
        TweakId::DisableTransparency,
        TweakId::ReduceAnimations,
        TweakId::DisableBackgroundApps,
        TweakId::DisableGameDvr,
        TweakId::EnableHags,
        TweakId::DisableNvidiaTelemetry,
    ];

    fn spec(self) -> Spec {
        match self {
            TweakId::MenuShowDelay => Spec {
                name: "Tăng tốc độ mở Menu",
                description: "Giảm độ trễ hiển thị menu ngữ cảnh từ 400ms xuống 80ms.",
                key: r"HKCU\Control Panel\Desktop",
                value_name: "MenuShowDelay",
                on: Val::Sz("80"),
                off: Val::Sz("400"),
                risk: RiskLevel::Safe,
                admin: false,
                reboot: false,
            },
            TweakId::DisableTransparency => Spec {
                name: "Tắt hiệu ứng trong suốt (Transparency)",
                description: "Giảm tải GPU tích hợp và tăng độ phản hồi cửa sổ Windows.",
                key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize",
                value_name: "EnableTransparency",
                on: Val::Dw(0),
                off: Val::Dw(1),
                risk: RiskLevel::Safe,
                admin: false,
                reboot: false,
            },
            TweakId::ReduceAnimations => Spec {
                name: "Giảm hiệu ứng hoạt ảnh thừa",
                description: "Chuyển VisualFXSetting sang chế độ ưu tiên hiệu năng (Best Performance).",
                key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects",
                value_name: "VisualFXSetting",
                on: Val::Dw(2),
                off: Val::Dw(0),
                risk: RiskLevel::Safe,
                admin: false,
                reboot: false,
            },
            TweakId::DisableBackgroundApps => Spec {
                name: "Tắt ứng dụng chạy nền không cần thiết",
                description: "Hạn chế app UWP chạy ngầm tiêu tốn RAM và pin laptop.",
                key: r"HKCU\Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications",
                value_name: "GlobalUserDisabled",
                on: Val::Dw(1),
                off: Val::Dw(0),
                risk: RiskLevel::Safe,
                admin: false,
                reboot: false,
            },
            TweakId::DisableGameDvr => Spec {
                name: "Tắt Game DVR / Quay nền",
                description: "Tránh tụt FPS và giảm chiếm dụng bộ nhớ đệm video khi chơi game.",
                key: r"HKCU\System\GameConfigStore",
                value_name: "GameDVR_Enabled",
                on: Val::Dw(0),
                off: Val::Dw(1),
                risk: RiskLevel::Moderate,
                admin: false,
                reboot: false,
            },
            TweakId::EnableHags => Spec {
                name: "Bật Hardware-Accelerated GPU Scheduling (HAGS)",
                description: "Giảm độ trễ hàng đợi GPU (cần quyền Admin, driver hỗ trợ và khởi động lại).",
                key: r"HKLM\SYSTEM\CurrentControlSet\Control\GraphicsDrivers",
                value_name: "HwSchMode",
                on: Val::Dw(2),
                off: Val::Dw(1),
                risk: RiskLevel::Advanced,
                admin: true,
                reboot: true,
            },
            TweakId::DisableNvidiaTelemetry => Spec {
                name: "Tắt NVIDIA Telemetry",
                description: "Tắt gửi dữ liệu chẩn đoán NVIDIA Control Panel (chỉ áp dụng máy có GPU NVIDIA, cần quyền Admin).",
                key: r"HKLM\SOFTWARE\NVIDIA Corporation\NvControlPanel2\Client",
                value_name: "OptInOrOutPreference",
                on: Val::Dw(0),
                off: Val::Dw(1),
                risk: RiskLevel::Safe,
                admin: true,
                reboot: false,
            },
        }
    }

    pub fn risk_level(self) -> RiskLevel {
        self.spec().risk
    }

    pub fn target_value(self, enable: bool) -> RegValueData {
        let s = self.spec();
        if enable { s.on.data() } else { s.off.data() }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct RegSnapshot {
    key: String,
    value_name: String,
    data: RegValueData,
}

fn snapshot_value(
    key: &str,
    value_name: &str,
    data: &RegValueData,
) -> Result<serde_json::Value, CoreError> {
    Ok(serde_json::to_value(RegSnapshot {
        key: key.to_string(),
        value_name: value_name.to_string(),
        data: data.clone(),
    })?)
}

// ---------------------------------------------------------------------------
// Engine
// ---------------------------------------------------------------------------

pub fn list_tweaks(reg: &dyn RegistryValueProvider) -> Vec<TweakItem> {
    TweakId::ALL
        .iter()
        .map(|&id| {
            let s = id.spec();
            let applied = reg
                .read_value(s.key, s.value_name)
                .map(|cur| cur == s.on.data())
                .unwrap_or(false);
            TweakItem {
                id,
                name: s.name.to_string(),
                description: s.description.to_string(),
                risk_level: s.risk,
                registry_key: s.key.to_string(),
                value_name: s.value_name.to_string(),
                requires_admin: s.admin,
                requires_reboot: s.reboot,
                applied,
            }
        })
        .collect()
}

pub fn apply_tweak<R: RegistryBackupProvider, P: RestorePointProvider>(
    reg: &dyn RegistryValueProvider,
    safety: &SafetyManager<R, P>,
    session_id: Uuid,
    id: TweakId,
    enable: bool,
) -> Result<ActionRecord, CoreError> {
    let s = id.spec();
    let before = reg.read_value(s.key, s.value_name)?;
    let after = id.target_value(enable);

    let reg_backup_path = if s.risk.requires_backup() {
        Some(safety.backup_registry_key(session_id, Uuid::new_v4(), s.key)?)
    } else {
        None
    };

    reg.write_value(s.key, s.value_name, &after)?;

    let action_type = if after == RegValueData::Absent {
        ActionType::RegistryDelete
    } else {
        ActionType::RegistrySet
    };

    safety.record_action(
        session_id,
        NewAction {
            module: ModuleId::Tweaks,
            target: format!("{}\\{}", s.key, s.value_name),
            action_type,
            risk_level: s.risk,
            description: format!("{} ({})", s.name, if enable { "Bật" } else { "Mặc định" }),
            before_value: snapshot_value(s.key, s.value_name, &before)?,
            after_value: snapshot_value(s.key, s.value_name, &after)?,
            reg_backup_path,
        },
    )
}

fn switch_power_plan<R: RegistryBackupProvider, P: RestorePointProvider>(
    power: &dyn PowerCfgProvider,
    safety: &SafetyManager<R, P>,
    session_id: Uuid,
    target_guid: &str,
) -> Result<ActionRecord, CoreError> {
    let before = power.active_plan()?;
    power.set_active_plan(target_guid)?;
    safety.record_action(
        session_id,
        NewAction {
            module: ModuleId::Tweaks,
            target: "active_power_plan".to_string(),
            action_type: ActionType::PowerPlan,
            risk_level: RiskLevel::Safe,
            description: format!("Chuyển Power Plan sang {target_guid}"),
            before_value: serde_json::Value::String(before.guid),
            after_value: serde_json::Value::String(target_guid.to_string()),
            reg_backup_path: None,
        },
    )
}

fn tally<T>(summary: &mut OperationSummary, label: &str, result: Result<T, CoreError>) {
    match result {
        Ok(_) => {
            summary.succeeded += 1;
            summary.messages.push(format!("{label}: thành công"));
        }
        Err(e) => {
            summary.failed += 1;
            summary.messages.push(format!("{label}: lỗi - {e}"));
        }
    }
}

pub fn apply_preset<R: RegistryBackupProvider, P: RestorePointProvider>(
    reg: &dyn RegistryValueProvider,
    power: &dyn PowerCfgProvider,
    safety: &SafetyManager<R, P>,
    preset: TweakPreset,
    create_restore_point: bool,
) -> Result<(SessionRecord, OperationSummary), CoreError> {
    let session = safety.begin_session(preset.title_vi(), create_restore_point)?;
    let mut summary = OperationSummary::new(ModuleId::Tweaks, preset.title_vi());
    if let Some(warn) = &session.restore_point_warning {
        summary.messages.push(format!("Cảnh báo Restore Point: {warn}"));
    }

    let plan_guid = match preset {
        TweakPreset::GamingHeavy => match power.ensure_ultimate_performance() {
            Ok(Some(guid)) => guid,
            Ok(None) => {
                summary.messages.push(
                    "Ultimate Performance không được hỗ trợ trên máy này, chuyển sang High Performance."
                        .to_string(),
                );
                GUID_HIGH_PERFORMANCE.to_string()
            }
            Err(e) => {
                summary.messages.push(format!(
                    "Không bật được Ultimate Performance ({e}), chuyển sang High Performance."
                ));
                GUID_HIGH_PERFORMANCE.to_string()
            }
        },
        TweakPreset::OfficeSmooth | TweakPreset::WindowsDefault => GUID_BALANCED.to_string(),
    };

    tally(
        &mut summary,
        "Power Plan",
        switch_power_plan(power, safety, session.session_id, &plan_guid),
    );

    let enable = preset != TweakPreset::WindowsDefault;
    for &id in preset.tweaks() {
        let label = id.spec().name;
        tally(
            &mut summary,
            label,
            apply_tweak(reg, safety, session.session_id, id, enable),
        );
    }

    summary.finish();
    let updated_session = safety
        .list_sessions()?
        .into_iter()
        .find(|s| s.session_id == session.session_id)
        .unwrap_or(session);
    Ok((updated_session, summary))
}

// ---------------------------------------------------------------------------
// Rollback
// ---------------------------------------------------------------------------

pub struct TweaksRollbackExecutor<'a> {
    pub reg: &'a dyn RegistryValueProvider,
    pub power: &'a dyn PowerCfgProvider,
}

impl RollbackExecutor for TweaksRollbackExecutor<'_> {
    fn revert_action(&self, action: &ActionRecord) -> Result<(), CoreError> {
        match action.action_type {
            ActionType::RegistrySet | ActionType::RegistryDelete => {
                let snap: RegSnapshot = serde_json::from_value(action.before_value.clone())?;
                self.reg.write_value(&snap.key, &snap.value_name, &snap.data)
            }
            ActionType::PowerPlan => {
                let guid = action.before_value.as_str().ok_or_else(|| {
                    CoreError::Validation(
                        "rollback: before_value của PowerPlan phải là chuỗi GUID".into(),
                    )
                })?;
                self.power.set_active_plan(guid)
            }
            other => Err(CoreError::Validation(format!(
                "rollback: không hỗ trợ loại thao tác {other:?}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// Per-App GPU Preference (DirectX UserGpuPreferences)
// ---------------------------------------------------------------------------

pub const GPU_PREFERENCES_KEY: &str = r"HKCU\Software\Microsoft\DirectX\UserGpuPreferences";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum GpuPreferenceMode {
    SystemDefault,
    PowerSaving,
    HighPerformance,
}

impl GpuPreferenceMode {
    pub fn to_reg_string(self) -> &'static str {
        match self {
            GpuPreferenceMode::SystemDefault => "GpuPreference=0;",
            GpuPreferenceMode::PowerSaving => "GpuPreference=1;",
            GpuPreferenceMode::HighPerformance => "GpuPreference=2;",
        }
    }

    pub fn label_vi(self) -> &'static str {
        match self {
            GpuPreferenceMode::SystemDefault => "Mặc định Windows",
            GpuPreferenceMode::PowerSaving => "Tiết kiệm pin (iGPU)",
            GpuPreferenceMode::HighPerformance => "Hiệu năng cao (GPU rời)",
        }
    }

    pub fn parse_reg_string(raw: &str) -> Option<Self> {
        let lower = raw.trim().to_ascii_lowercase();
        if lower.contains("gpupreference=2") {
            Some(GpuPreferenceMode::HighPerformance)
        } else if lower.contains("gpupreference=1") {
            Some(GpuPreferenceMode::PowerSaving)
        } else if lower.contains("gpupreference=0") {
            Some(GpuPreferenceMode::SystemDefault)
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AppGpuPreference {
    pub exe_path: String,
    pub preference: GpuPreferenceMode,
}

pub fn validate_exe_path(exe_path: &str) -> Result<String, CoreError> {
    let trimmed = exe_path.trim().trim_matches('"').trim();
    if trimmed.len() <= 4
        || trimmed.chars().any(|c| matches!(c, '\0' | '\r' | '\n' | '"'))
        || !trimmed.to_ascii_lowercase().ends_with(".exe")
    {
        return Err(CoreError::Validation(
            "Đường dẫn ứng dụng không hợp lệ (cần đường dẫn file .exe hợp lệ).".into(),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn parse_gpu_preferences_query(stdout: &str) -> Vec<AppGpuPreference> {
    let mut items = Vec::new();
    for line in stdout.lines() {
        let trimmed = line.trim();
        let Some((left, right)) = trimmed.split_once("REG_SZ") else {
            continue;
        };
        let exe_path = left.trim();
        if exe_path.is_empty() || exe_path.eq_ignore_ascii_case("DirectXUserGlobalSettings") {
            continue;
        }
        if let Some(preference) = GpuPreferenceMode::parse_reg_string(right) {
            items.push(AppGpuPreference {
                exe_path: exe_path.to_string(),
                preference,
            });
        }
    }
    items.sort_by(|a, b| a.exe_path.to_ascii_lowercase().cmp(&b.exe_path.to_ascii_lowercase()));
    items
}

pub fn list_app_gpu_preferences() -> Result<Vec<AppGpuPreference>, CoreError> {
    let out = run_reg(&["query", GPU_PREFERENCES_KEY])?;
    if !out.status.success() {
        return Ok(Vec::new());
    }
    Ok(parse_gpu_preferences_query(&String::from_utf8_lossy(&out.stdout)))
}

pub fn set_app_gpu_preference<R: RegistryBackupProvider, P: RestorePointProvider>(
    reg: &dyn RegistryValueProvider,
    safety: &SafetyManager<R, P>,
    session_id: Uuid,
    exe_path: &str,
    mode: GpuPreferenceMode,
) -> Result<ActionRecord, CoreError> {
    let clean_path = validate_exe_path(exe_path)?;
    let before = reg.read_value(GPU_PREFERENCES_KEY, &clean_path)?;
    let after = RegValueData::String(mode.to_reg_string().to_string());
    reg.write_value(GPU_PREFERENCES_KEY, &clean_path, &after)?;

    let file_name = std::path::Path::new(&clean_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&clean_path);

    safety.record_action(
        session_id,
        NewAction {
            module: ModuleId::Tweaks,
            target: format!("{GPU_PREFERENCES_KEY}\\{clean_path}"),
            action_type: ActionType::RegistrySet,
            risk_level: RiskLevel::Safe,
            description: format!("Ưu tiên GPU ({}) cho {file_name}", mode.label_vi()),
            before_value: snapshot_value(GPU_PREFERENCES_KEY, &clean_path, &before)?,
            after_value: snapshot_value(GPU_PREFERENCES_KEY, &clean_path, &after)?,
            reg_backup_path: None,
        },
    )
}

pub fn remove_app_gpu_preference<R: RegistryBackupProvider, P: RestorePointProvider>(
    reg: &dyn RegistryValueProvider,
    safety: &SafetyManager<R, P>,
    session_id: Uuid,
    exe_path: &str,
) -> Result<ActionRecord, CoreError> {
    let clean_path = validate_exe_path(exe_path)?;
    let before = reg.read_value(GPU_PREFERENCES_KEY, &clean_path)?;
    let after = RegValueData::Absent;
    reg.write_value(GPU_PREFERENCES_KEY, &clean_path, &after)?;

    let file_name = std::path::Path::new(&clean_path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&clean_path);

    safety.record_action(
        session_id,
        NewAction {
            module: ModuleId::Tweaks,
            target: format!("{GPU_PREFERENCES_KEY}\\{clean_path}"),
            action_type: ActionType::RegistryDelete,
            risk_level: RiskLevel::Safe,
            description: format!("Xóa cấu hình ưu tiên GPU của {file_name}"),
            before_value: snapshot_value(GPU_PREFERENCES_KEY, &clean_path, &before)?,
            after_value: snapshot_value(GPU_PREFERENCES_KEY, &clean_path, &after)?,
            reg_backup_path: None,
        },
    )
}
