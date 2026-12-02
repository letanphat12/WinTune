//! Tauri v2 command layer: kết nối `wintune_core` ra giao diện React/TS bất đồng bộ.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use tauri::State;
use uuid::Uuid;

use crate::adapters::windows::cleaner::{
    clean_junk, scan_junk, CategoryPaths, CleanReport, JunkCategoryId, JunkScanItem,
    SysinfoBrowserChecker,
};
use crate::adapters::windows::memory::{
    AutoCleanConfig, MemoryAutoCleaner, MemoryCleanResult, MemoryOptimizerProvider, ProcessMemInfo,
    WindowsMemoryOptimizer,
};
use crate::adapters::windows::power::{PowerCfgProvider, PowerPlanInfo, WindowsPowerCfgProvider};
use crate::adapters::windows::services::{
    curated_service, safe_set_start_mode, ServiceItem, ServiceProvider, ServiceStartMode,
    WindowsServiceProvider,
};
use crate::adapters::windows::startup::{StartupItem, StartupProvider, WindowsStartupProvider};
use crate::adapters::windows::telemetry::{
    TelemetryProvider, TelemetrySnapshot, WindowsTelemetryProvider,
};
use crate::adapters::windows::tweaks::{
    self as win_tweaks, apply_preset, apply_tweak, AppGpuPreference, GpuPreferenceMode, TweakId,
    TweakItem, TweakPreset, TweaksRollbackExecutor, WindowsRegistryValueProvider,
};
use crate::core::cancellation::CancellationToken;
use crate::core::health::{compute_health_report, QuickHealthInput, QuickHealthReport};
use crate::core::models::{ActionType, CoreError, ModuleId, OperationSummary, RiskLevel};
use crate::core::paths::AppPaths;
use crate::core::uac::{UacProvider, UacStatus, WindowsUacProvider};
use crate::safety::{
    ActionRecord, NewAction, RestorePointProvider, RestorePointResult, RollbackExecutor,
    RollbackReport, SafetyManager, SessionRecord, WindowsRegExeProvider,
    WindowsRestorePointProvider,
};

// ---------------------------------------------------------------------------
// Global State
// ---------------------------------------------------------------------------

pub struct AppState {
    pub paths: AppPaths,
    pub telemetry: Mutex<WindowsTelemetryProvider>,
    pub auto_clean: Mutex<MemoryAutoCleaner>,
    pub cancel: CancellationToken,
    pub safety: SafetyManager<WindowsRegExeProvider, WindowsRestorePointProvider>,
}

impl AppState {
    pub fn new(paths: AppPaths) -> Arc<Self> {
        let safety = SafetyManager::new(
            paths.clone(),
            WindowsRegExeProvider::new(),
            WindowsRestorePointProvider::new(),
        );
        Arc::new(Self {
            paths,
            telemetry: Mutex::new(WindowsTelemetryProvider::new()),
            auto_clean: Mutex::new(MemoryAutoCleaner::new(AutoCleanConfig::default())),
            cancel: CancellationToken::new(),
            safety,
        })
    }
}

type AppStateArg<'a> = State<'a, Arc<AppState>>;

// ---------------------------------------------------------------------------
// DTOs (snake_case khớp với TypeScript)
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
pub struct QuickHealthResponse {
    pub report: QuickHealthReport,
    pub telemetry: TelemetrySnapshot,
    pub junk_bytes: u64,
    pub enabled_startup_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct PresetApplyResponse {
    pub session: SessionRecord,
    pub summary: OperationSummary,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppPathsDto {
    pub root: String,
    pub logs_dir: String,
    pub backups_dir: String,
    pub audit_ledger_path: String,
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------

fn e2s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn lock<'a, T>(m: &'a Mutex<T>, what: &str) -> Result<MutexGuard<'a, T>, String> {
    m.lock()
        .map_err(|_| format!("internal lock poisoned: {what}"))
}

fn now_epoch_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn parse_uuid(raw: &str, what: &str) -> Result<Uuid, String> {
    Uuid::parse_str(raw.trim()).map_err(|e| format!("invalid {what} '{raw}': {e}"))
}

async fn blocking<T, F>(f: F) -> Result<T, String>
where
    F: FnOnce() -> Result<T, String> + Send + 'static,
    T: Send + 'static,
{
    tokio::task::spawn_blocking(f)
        .await
        .map_err(|e| format!("background task failed: {e}"))?
}

fn service_mode_label(mode: ServiceStartMode) -> &'static str {
    match mode {
        ServiceStartMode::Automatic => "Automatic",
        ServiceStartMode::Manual => "Manual",
        ServiceStartMode::Disabled => "Disabled",
        ServiceStartMode::Unknown => "Unknown",
    }
}

fn parse_service_mode_value(val: &serde_json::Value) -> Result<ServiceStartMode, CoreError> {
    let raw = val.as_str().ok_or_else(|| {
        CoreError::Validation("service before_value phải là chuỗi ServiceStartMode".into())
    })?;
    match raw.trim().to_ascii_lowercase().as_str() {
        "automatic" | "auto" => Ok(ServiceStartMode::Automatic),
        "manual" | "demand" => Ok(ServiceStartMode::Manual),
        "disabled" => Ok(ServiceStartMode::Disabled),
        _ => Err(CoreError::Validation(format!(
            "Chế độ service không hợp lệ để hoàn tác: {raw}"
        ))),
    }
}

// ---------------------------------------------------------------------------
// Composite Rollback Executor
// ---------------------------------------------------------------------------

pub struct WindowsCompositeRollback {
    reg: WindowsRegistryValueProvider,
    power: WindowsPowerCfgProvider,
    startup: WindowsStartupProvider,
    services: WindowsServiceProvider,
}

impl WindowsCompositeRollback {
    pub fn new() -> Self {
        Self {
            reg: WindowsRegistryValueProvider::new(),
            power: WindowsPowerCfgProvider::new(),
            startup: WindowsStartupProvider::new(),
            services: WindowsServiceProvider::new(),
        }
    }
}

impl Default for WindowsCompositeRollback {
    fn default() -> Self {
        Self::new()
    }
}

impl RollbackExecutor for WindowsCompositeRollback {
    fn revert_action(&self, action: &ActionRecord) -> Result<(), CoreError> {
        match action.action_type {
            ActionType::RegistrySet | ActionType::RegistryDelete | ActionType::PowerPlan => {
                TweaksRollbackExecutor {
                    reg: &self.reg,
                    power: &self.power,
                }
                .revert_action(action)
            }
            ActionType::StartupToggle => {
                let obj = action.before_value.as_object().ok_or_else(|| {
                    CoreError::Validation("rollback: startup before_value không hợp lệ".into())
                })?;
                let enabled = obj
                    .get("enabled")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or_else(|| {
                        CoreError::Validation("rollback: thiếu trường enabled cho startup".into())
                    })?;
                let item: StartupItem = if let Some(raw_item) = obj.get("item") {
                    serde_json::from_value(raw_item.clone())?
                } else {
                    let id = obj
                        .get("id")
                        .and_then(serde_json::Value::as_str)
                        .unwrap_or(&action.target);
                    self.startup
                        .list_startup_items()?
                        .into_iter()
                        .find(|i| i.id == id)
                        .ok_or_else(|| {
                            CoreError::Validation(format!(
                                "rollback: không tìm thấy mục khởi động {id}"
                            ))
                        })?
                };
                self.startup.set_startup_enabled(&item, enabled)
            }
            ActionType::ServiceStartType => {
                let mode = parse_service_mode_value(&action.before_value)?;
                safe_set_start_mode(&self.services, &action.target, mode)
            }
            other => Err(CoreError::Validation(format!(
                "rollback không hỗ trợ loại thao tác {other:?}"
            ))),
        }
    }
}

// ---------------------------------------------------------------------------
// 25 Tauri Commands
// ---------------------------------------------------------------------------

#[tauri::command]
pub async fn get_uac_status() -> Result<UacStatus, String> {
    blocking(|| WindowsUacProvider::new().status().map_err(e2s)).await
}

#[tauri::command]
pub async fn restart_as_admin(app: tauri::AppHandle) -> Result<(), String> {
    blocking(|| {
        let exe = crate::core::uac::resolve_current_exe().map_err(e2s)?;
        WindowsUacProvider::new()
            .restart_as_admin(&exe, &[])
            .map_err(e2s)
    })
    .await?;
    app.exit(0);
    Ok(())
}

#[tauri::command]
pub async fn get_telemetry_snapshot(state: AppStateArg<'_>) -> Result<TelemetrySnapshot, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let snap = lock(&st.telemetry, "telemetry")?.sample().map_err(e2s)?;
        if let Ok(mut cleaner) = lock(&st.auto_clean, "auto_clean") {
            if let Err(e) = cleaner.maybe_clean(
                &WindowsMemoryOptimizer::new(),
                &snap,
                now_epoch_secs(),
            ) {
                tracing::warn!("auto memory clean failed: {e}");
            }
        }
        Ok(snap)
    })
    .await
}

#[tauri::command]
pub async fn run_quick_health_scan(state: AppStateArg<'_>) -> Result<QuickHealthResponse, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let telemetry = lock(&st.telemetry, "telemetry")?.sample().map_err(e2s)?;

        st.cancel.reset();
        let junk = scan_junk(&CategoryPaths::from_env(), &SysinfoBrowserChecker, &st.cancel)
            .map_err(e2s)?;
        let junk_bytes: u64 = junk.iter().map(|i| i.total_bytes).sum();

        let enabled_startup_count = WindowsStartupProvider::new()
            .list_startup_items()
            .map_err(e2s)?
            .iter()
            .filter(|i| i.enabled)
            .count();

        let report = compute_health_report(&QuickHealthInput {
            telemetry: telemetry.clone(),
            junk_bytes,
            enabled_startup_count,
        });
        Ok(QuickHealthResponse {
            report,
            telemetry,
            junk_bytes,
            enabled_startup_count,
        })
    })
    .await
}

#[tauri::command]
pub async fn get_top_processes(
    limit: usize,
    include_protected: bool,
) -> Result<Vec<ProcessMemInfo>, String> {
    blocking(move || {
        WindowsMemoryOptimizer::new()
            .top_processes(limit, include_protected)
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn optimize_memory_now(purge_standby: bool) -> Result<MemoryCleanResult, String> {
    blocking(move || {
        WindowsMemoryOptimizer::new()
            .optimize_memory(purge_standby)
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn get_auto_clean_config(state: AppStateArg<'_>) -> Result<AutoCleanConfig, String> {
    Ok(lock(&state.auto_clean, "auto_clean")?.config.clone())
}

#[tauri::command]
pub async fn update_auto_clean_config(
    state: AppStateArg<'_>,
    config: AutoCleanConfig,
) -> Result<AutoCleanConfig, String> {
    config.validate().map_err(e2s)?;
    let mut cleaner = lock(&state.auto_clean, "auto_clean")?;
    cleaner.config = config.clone();
    Ok(config)
}

#[tauri::command]
pub async fn list_startup_items() -> Result<Vec<StartupItem>, String> {
    blocking(|| WindowsStartupProvider::new().list_startup_items().map_err(e2s)).await
}

#[tauri::command]
pub async fn toggle_startup_item(
    state: AppStateArg<'_>,
    id: String,
    enabled: bool,
    create_restore_point: bool,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let provider = WindowsStartupProvider::new();
        let items = provider.list_startup_items().map_err(e2s)?;
        let item = items
            .into_iter()
            .find(|i| i.id == id)
            .ok_or_else(|| format!("Không tìm thấy mục khởi động: {id}"))?;
        let before = item.enabled;

        let session = st
            .safety
            .begin_session(format!("Khởi động: {}", item.name), create_restore_point)
            .map_err(e2s)?;
        provider.set_startup_enabled(&item, enabled).map_err(e2s)?;
        st.safety
            .record_action(
                session.session_id,
                NewAction {
                    module: ModuleId::StartupServices,
                    target: item.id.clone(),
                    action_type: ActionType::StartupToggle,
                    risk_level: item.risk_level,
                    description: format!(
                        "{} khởi động cùng Windows: {}",
                        if enabled { "Bật" } else { "Tắt" },
                        item.name
                    ),
                    before_value: serde_json::json!({ "id": item.id, "enabled": before, "item": item }),
                    after_value: serde_json::json!({ "id": item.id, "enabled": enabled }),
                    reg_backup_path: None,
                },
            )
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn list_services() -> Result<Vec<ServiceItem>, String> {
    blocking(|| WindowsServiceProvider::new().list_services().map_err(e2s)).await
}

#[tauri::command]
pub async fn set_service_mode(
    state: AppStateArg<'_>,
    name: String,
    mode: ServiceStartMode,
    create_restore_point: bool,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let provider = WindowsServiceProvider::new();
        let current = provider
            .list_services()
            .map_err(e2s)?
            .into_iter()
            .find(|s| s.name.eq_ignore_ascii_case(&name));
        let before_mode = current
            .as_ref()
            .map(|s| s.start_mode)
            .unwrap_or(ServiceStartMode::Manual);
        let risk_level = curated_service(&name)
            .map(|c| c.risk_level)
            .unwrap_or(RiskLevel::Moderate);

        safe_set_start_mode(&provider, &name, mode).map_err(e2s)?;

        let session = st
            .safety
            .begin_session(format!("Dịch vụ: {name}"), create_restore_point)
            .map_err(e2s)?;
        st.safety
            .record_action(
                session.session_id,
                NewAction {
                    module: ModuleId::StartupServices,
                    target: name.clone(),
                    action_type: ActionType::ServiceStartType,
                    risk_level,
                    description: format!(
                        "Đổi chế độ dịch vụ {name}: {} -> {}",
                        service_mode_label(before_mode),
                        service_mode_label(mode)
                    ),
                    before_value: serde_json::Value::String(service_mode_label(before_mode).into()),
                    after_value: serde_json::Value::String(service_mode_label(mode).into()),
                    reg_backup_path: None,
                },
            )
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn scan_junk_categories(state: AppStateArg<'_>) -> Result<Vec<JunkScanItem>, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        st.cancel.reset();
        scan_junk(&CategoryPaths::from_env(), &SysinfoBrowserChecker, &st.cancel).map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn clean_junk_categories(
    state: AppStateArg<'_>,
    items: Vec<JunkScanItem>,
    selected: Vec<JunkCategoryId>,
) -> Result<CleanReport, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        st.cancel.reset();
        clean_junk(&items, &selected, &st.cancel).map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn cancel_current_operation(state: AppStateArg<'_>) -> Result<(), String> {
    state.cancel.cancel();
    Ok(())
}

#[tauri::command]
pub async fn list_power_plans() -> Result<Vec<PowerPlanInfo>, String> {
    blocking(|| WindowsPowerCfgProvider::new().list_plans().map_err(e2s)).await
}

#[tauri::command]
pub async fn set_power_plan(
    state: AppStateArg<'_>,
    guid: String,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let power = WindowsPowerCfgProvider::new();
        let before = power.active_plan().map_err(e2s)?;
        power.set_active_plan(&guid).map_err(e2s)?;
        let session = st
            .safety
            .begin_session(format!("Power Plan: {guid}"), false)
            .map_err(e2s)?;
        st.safety
            .record_action(
                session.session_id,
                NewAction {
                    module: ModuleId::Tweaks,
                    target: "active_power_plan".to_string(),
                    action_type: ActionType::PowerPlan,
                    risk_level: RiskLevel::Safe,
                    description: format!("Đổi Power Plan từ {} sang {guid}", before.name),
                    before_value: serde_json::Value::String(before.guid),
                    after_value: serde_json::Value::String(guid),
                    reg_backup_path: None,
                },
            )
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn list_tweaks() -> Result<Vec<TweakItem>, String> {
    blocking(|| Ok(win_tweaks::list_tweaks(&WindowsRegistryValueProvider::new()))).await
}

#[tauri::command]
pub async fn apply_single_tweak(
    state: AppStateArg<'_>,
    id: TweakId,
    enable: bool,
    create_restore_point: bool,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let reg = WindowsRegistryValueProvider::new();
        let session = st
            .safety
            .begin_session(format!("Tinh chỉnh: {id:?}"), create_restore_point)
            .map_err(e2s)?;
        apply_tweak(&reg, &st.safety, session.session_id, id, enable).map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn apply_tweak_preset(
    state: AppStateArg<'_>,
    preset: TweakPreset,
    create_restore_point: bool,
) -> Result<PresetApplyResponse, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let reg = WindowsRegistryValueProvider::new();
        let power = WindowsPowerCfgProvider::new();
        let (session, summary) =
            apply_preset(&reg, &power, &st.safety, preset, create_restore_point).map_err(e2s)?;
        Ok(PresetApplyResponse { session, summary })
    })
    .await
}

#[tauri::command]
pub async fn list_app_gpu_preferences() -> Result<Vec<AppGpuPreference>, String> {
    blocking(|| win_tweaks::list_app_gpu_preferences().map_err(e2s)).await
}

#[tauri::command]
pub async fn set_app_gpu_preference(
    state: AppStateArg<'_>,
    exe_path: String,
    preference: GpuPreferenceMode,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let reg = WindowsRegistryValueProvider::new();
        let name = std::path::Path::new(exe_path.trim())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("App")
            .to_string();
        let session = st
            .safety
            .begin_session(format!("GPU ưu tiên: {name}"), false)
            .map_err(e2s)?;
        win_tweaks::set_app_gpu_preference(&reg, &st.safety, session.session_id, &exe_path, preference)
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn remove_app_gpu_preference(
    state: AppStateArg<'_>,
    exe_path: String,
) -> Result<ActionRecord, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let reg = WindowsRegistryValueProvider::new();
        let name = std::path::Path::new(exe_path.trim())
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("App")
            .to_string();
        let session = st
            .safety
            .begin_session(format!("Xóa cấu hình GPU: {name}"), false)
            .map_err(e2s)?;
        win_tweaks::remove_app_gpu_preference(&reg, &st.safety, session.session_id, &exe_path)
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn list_audit_sessions(state: AppStateArg<'_>) -> Result<Vec<SessionRecord>, String> {
    let st = Arc::clone(&state);
    blocking(move || {
        let mut sessions = st.safety.list_sessions().map_err(e2s)?;
        sessions.reverse();
        Ok(sessions)
    })
    .await
}

#[tauri::command]
pub async fn create_manual_restore_point(description: String) -> Result<RestorePointResult, String> {
    blocking(move || {
        WindowsRestorePointProvider::new()
            .create_restore_point(&description)
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn rollback_action(
    state: AppStateArg<'_>,
    action_id: String,
) -> Result<RollbackReport, String> {
    let id = parse_uuid(&action_id, "action id")?;
    let st = Arc::clone(&state);
    blocking(move || {
        st.safety
            .rollback_action(id, &WindowsCompositeRollback::new())
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn rollback_session(
    state: AppStateArg<'_>,
    session_id: String,
) -> Result<RollbackReport, String> {
    let id = parse_uuid(&session_id, "session id")?;
    let st = Arc::clone(&state);
    blocking(move || {
        st.safety
            .rollback_session(id, &WindowsCompositeRollback::new())
            .map_err(e2s)
    })
    .await
}

#[tauri::command]
pub async fn get_app_paths(state: AppStateArg<'_>) -> Result<AppPathsDto, String> {
    let p = &state.paths;
    Ok(AppPathsDto {
        root: p.root.to_string_lossy().into_owned(),
        logs_dir: p.logs_dir.to_string_lossy().into_owned(),
        backups_dir: p.backups_dir.to_string_lossy().into_owned(),
        audit_ledger_path: p.audit_ledger_path().to_string_lossy().into_owned(),
    })
}

pub fn invoke_handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        get_uac_status,
        restart_as_admin,
        get_telemetry_snapshot,
        run_quick_health_scan,
        get_top_processes,
        optimize_memory_now,
        get_auto_clean_config,
        update_auto_clean_config,
        list_startup_items,
        toggle_startup_item,
        list_services,
        set_service_mode,
        scan_junk_categories,
        clean_junk_categories,
        cancel_current_operation,
        list_power_plans,
        set_power_plan,
        list_tweaks,
        apply_single_tweak,
        apply_tweak_preset,
        list_app_gpu_preferences,
        set_app_gpu_preference,
        remove_app_gpu_preference,
        list_audit_sessions,
        create_manual_restore_point,
        rollback_action,
        rollback_session,
        get_app_paths,
    ]
}
