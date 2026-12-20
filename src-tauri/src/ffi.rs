//! C ABI FFI layer exposing `wintune_core` to WinUI 3 (.NET 8) via `wintune_core.dll`.
//!
//! Exports `wintune_init`, `wintune_invoke`, and `wintune_free_string`. All entry points
//! catch Rust panics before crossing the C ABI boundary and avoid `.unwrap()`/`.expect()`.

use std::ffi::{CStr, CString};
use std::os::raw::c_char;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::{Map, Value};
use tokio::runtime::{Builder as RuntimeBuilder, Runtime};
use uuid::Uuid;

use crate::adapters::windows::bloatware::{safe_remove_appx, AppxProvider, WindowsAppxProvider};
use crate::adapters::windows::cleaner::{
    clean_junk, scan_junk, CategoryPaths, JunkCategoryId, JunkScanItem, SysinfoBrowserChecker,
};
use crate::adapters::windows::hardware::{
    self as win_hw, AsusPerformanceMode, LenovoBatteryMode, LenovoThermalMode,
};
use crate::adapters::windows::lenovo::{
    self as win_lenovo, AlwaysOnUsbMode, HybridMode, InstantBootMode,
    LenovoCustomModeSavePayload, LenovoPowerMode, WhiteKeyboardBacklightMode,
};
use crate::adapters::windows::memory::{
    AutoCleanConfig, MemoryOptimizerProvider, WindowsMemoryOptimizer,
};
use crate::adapters::windows::power::{PowerCfgProvider, WindowsPowerCfgProvider};
use crate::adapters::windows::services::{
    curated_service, safe_set_start_mode, ServiceProvider, ServiceStartMode,
    WindowsServiceProvider,
};
use crate::adapters::windows::startup::{StartupProvider, WindowsStartupProvider};
use crate::adapters::windows::tasks::{
    curated_task, safe_set_task_enabled, ScheduledTaskProvider, WindowsScheduledTaskProvider,
};
use crate::adapters::windows::telemetry::TelemetryProvider;
use crate::adapters::windows::tweaks::{
    self as win_tweaks, apply_preset, apply_tweak, GpuPreferenceMode, TweakId, TweakPreset,
    WindowsRegistryValueProvider,
};
use crate::commands::{
    AppPathsDto, AppState, PresetApplyResponse, QuickHealthResponse, WindowsCompositeRollback,
};
use crate::core::health::{compute_health_report, QuickHealthInput};
use crate::core::logging::{init_logging, LogGuard};
use crate::core::models::{ActionType, ModuleId, RiskLevel};
use crate::core::paths::AppPaths;
use crate::core::uac::{resolve_current_exe, UacProvider, WindowsUacProvider};
use crate::safety::{NewAction, RestorePointProvider, WindowsRestorePointProvider};

static INIT_LOCK: Mutex<()> = Mutex::new(());
static APP_STATE: OnceLock<Arc<AppState>> = OnceLock::new();
static LOG_GUARD: OnceLock<LogGuard> = OnceLock::new();
static TOKIO_RT: OnceLock<Runtime> = OnceLock::new();

#[derive(Serialize)]
struct FfiOk<T: Serialize> {
    ok: bool,
    data: T,
}

#[derive(Serialize)]
struct FfiErr<'a> {
    ok: bool,
    error: &'a str,
}

fn to_c_string_sanitized(s: &str) -> *mut c_char {
    let cleaned = if s.as_bytes().contains(&0) {
        s.replace('\0', " ")
    } else {
        s.to_owned()
    };
    match CString::new(cleaned) {
        Ok(c) => c.into_raw(),
        Err(_) => {
            let fallback = b"{\"ok\":false,\"error\":\"FFI string allocation failed\"}";
            CString::new(fallback.as_slice())
                .map(CString::into_raw)
                .unwrap_or(std::ptr::null_mut())
        }
    }
}

fn ok_ptr<T: Serialize>(data: T) -> *mut c_char {
    match serde_json::to_string(&FfiOk { ok: true, data }) {
        Ok(json) => to_c_string_sanitized(&json),
        Err(e) => err_ptr(&format!("serialize error: {e}")),
    }
}

fn err_ptr(msg: &str) -> *mut c_char {
    match serde_json::to_string(&FfiErr {
        ok: false,
        error: msg,
    }) {
        Ok(json) => to_c_string_sanitized(&json),
        Err(_) => to_c_string_sanitized("{\"ok\":false,\"error\":\"serialization error\"}"),
    }
}

fn panic_payload_msg(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "unknown panic in Rust FFI".to_string()
    }
}

fn ensure_initialized() -> Result<(&'static Arc<AppState>, &'static Runtime), String> {
    if let (Some(st), Some(rt)) = (APP_STATE.get(), TOKIO_RT.get()) {
        return Ok((st, rt));
    }

    let _guard = INIT_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    if APP_STATE.get().is_none() {
        let paths = AppPaths::from_env().map_err(|e| format!("resolve app paths: {e}"))?;
        paths
            .ensure_dirs()
            .map_err(|e| format!("create app directories: {e}"))?;
        if LOG_GUARD.get().is_none() {
            if let Ok(guard) = init_logging(&paths.logs_dir, "info") {
                let _ = LOG_GUARD.set(guard);
            }
        }
        let state = AppState::new(paths);
        let _ = APP_STATE.set(state);
    }

    if TOKIO_RT.get().is_none() {
        let rt = RuntimeBuilder::new_multi_thread()
            .enable_all()
            .thread_name("wintune-ffi-worker")
            .build()
            .map_err(|e| format!("create tokio runtime: {e}"))?;
        let _ = TOKIO_RT.set(rt);
    }

    match (APP_STATE.get(), TOKIO_RT.get()) {
        (Some(st), Some(rt)) => Ok((st, rt)),
        _ => Err("FFI runtime initialization incomplete".to_string()),
    }
}

fn e2s<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn lock<'a, T>(m: &'a Mutex<T>, what: &str) -> Result<std::sync::MutexGuard<'a, T>, String> {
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

fn service_mode_label(mode: ServiceStartMode) -> &'static str {
    match mode {
        ServiceStartMode::Automatic => "Automatic",
        ServiceStartMode::Manual => "Manual",
        ServiceStartMode::Disabled => "Disabled",
        ServiceStartMode::Unknown => "Unknown",
    }
}

fn parse_c_str(ptr: *const c_char, label: &str) -> Result<String, String> {
    if ptr.is_null() {
        return Err(format!("{label} pointer is null"));
    }
    let cstr = unsafe { CStr::from_ptr(ptr) };
    cstr.to_str()
        .map(|s| s.to_owned())
        .map_err(|e| format!("{label} is not valid UTF-8: {e}"))
}

fn parse_args_object(args_json: *const c_char) -> Result<Map<String, Value>, String> {
    if args_json.is_null() {
        return Ok(Map::new());
    }
    let raw = parse_c_str(args_json, "args_json")?;
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed == "null" {
        return Ok(Map::new());
    }
    let val: Value =
        serde_json::from_str(trimmed).map_err(|e| format!("invalid args_json: {e}"))?;
    match val {
        Value::Object(map) => Ok(map),
        Value::Null => Ok(Map::new()),
        _ => Err("args_json must be a JSON object".to_string()),
    }
}

fn get_field<'a>(obj: &'a Map<String, Value>, snake: &str, camel: &str) -> Option<&'a Value> {
    obj.get(snake).or_else(|| obj.get(camel))
}

fn req_arg<T: DeserializeOwned>(
    obj: &Map<String, Value>,
    snake: &str,
    camel: &str,
) -> Result<T, String> {
    let val = get_field(obj, snake, camel)
        .ok_or_else(|| format!("missing required argument '{snake}'"))?;
    serde_json::from_value(val.clone())
        .map_err(|e| format!("invalid argument '{snake}': {e}"))
}

fn opt_arg<T: DeserializeOwned>(
    obj: &Map<String, Value>,
    snake: &str,
    camel: &str,
    default: T,
) -> Result<T, String> {
    match get_field(obj, snake, camel) {
        None | Some(Value::Null) => Ok(default),
        Some(val) => serde_json::from_value(val.clone())
            .map_err(|e| format!("invalid argument '{snake}': {e}")),
    }
}

fn run_blocking<T, F>(rt: &Runtime, f: F) -> Result<T, String>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    rt.block_on(async move {
        tokio::task::spawn_blocking(f)
            .await
            .map_err(|e| format!("background task failed: {e}"))?
    })
}

fn app_paths_dto(state: &AppState) -> AppPathsDto {
    let p = &state.paths;
    AppPathsDto {
        root: p.root.to_string_lossy().into_owned(),
        logs_dir: p.logs_dir.to_string_lossy().into_owned(),
        backups_dir: p.backups_dir.to_string_lossy().into_owned(),
        audit_ledger_path: p.audit_ledger_path().to_string_lossy().into_owned(),
    }
}

fn dispatch_command(cmd: &str, args: &Map<String, Value>) -> Result<Value, String> {
    let (state, rt) = ensure_initialized()?;

    match cmd {
        "get_uac_status" => {
            let res = run_blocking(rt, || WindowsUacProvider::new().status().map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "restart_as_admin" => {
            run_blocking(rt, || {
                let exe = resolve_current_exe().map_err(e2s)?;
                WindowsUacProvider::new()
                    .restart_as_admin(&exe, &[])
                    .map_err(e2s)
            })?;
            Ok(serde_json::json!({ "launched": true }))
        }
        "get_telemetry_snapshot" => {
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "run_quick_health_scan" => {
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_top_processes" => {
            let limit: usize = opt_arg(args, "limit", "limit", 10)?;
            let include_protected: bool =
                opt_arg(args, "include_protected", "includeProtected", false)?;
            let res = run_blocking(rt, move || {
                WindowsMemoryOptimizer::new()
                    .top_processes(limit, include_protected)
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "optimize_memory_now" => {
            let purge_standby: bool = opt_arg(args, "purge_standby", "purgeStandby", false)?;
            let res = run_blocking(rt, move || {
                WindowsMemoryOptimizer::new()
                    .optimize_memory(purge_standby)
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_auto_clean_config" => {
            let cfg = lock(&state.auto_clean, "auto_clean")?.config.clone();
            serde_json::to_value(cfg).map_err(e2s)
        }
        "update_auto_clean_config" => {
            let config: AutoCleanConfig = req_arg(args, "config", "config")?;
            config.validate().map_err(e2s)?;
            let mut cleaner = lock(&state.auto_clean, "auto_clean")?;
            cleaner.config = config.clone();
            serde_json::to_value(config).map_err(e2s)
        }
        "list_startup_items" => {
            let res =
                run_blocking(rt, || WindowsStartupProvider::new().list_startup_items().map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "toggle_startup_item" => {
            let id: String = req_arg(args, "id", "id")?;
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
                            before_value: serde_json::json!({
                                "id": item.id,
                                "enabled": before,
                                "item": item
                            }),
                            after_value: serde_json::json!({ "id": item.id, "enabled": enabled }),
                            reg_backup_path: None,
                        },
                    )
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "list_services" => {
            let res = run_blocking(rt, || {
                WindowsServiceProvider::new().list_services().map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "set_service_mode" => {
            let name: String = req_arg(args, "name", "name")?;
            let mode: ServiceStartMode = req_arg(args, "mode", "mode")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
                            before_value: Value::String(service_mode_label(before_mode).into()),
                            after_value: Value::String(service_mode_label(mode).into()),
                            reg_backup_path: None,
                        },
                    )
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "scan_junk_categories" => {
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                st.cancel.reset();
                scan_junk(&CategoryPaths::from_env(), &SysinfoBrowserChecker, &st.cancel)
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "clean_junk_categories" => {
            let items: Vec<JunkScanItem> = req_arg(args, "items", "items")?;
            let selected: Vec<JunkCategoryId> = req_arg(args, "selected", "selected")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                st.cancel.reset();
                clean_junk(&items, &selected, &st.cancel).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "cancel_current_operation" => {
            state.cancel.cancel();
            Ok(serde_json::json!({ "cancelled": true }))
        }
        "list_power_plans" => {
            let res = run_blocking(rt, || {
                WindowsPowerCfgProvider::new().list_plans().map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "set_power_plan" => {
            let guid: String = req_arg(args, "guid", "guid")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
                            before_value: Value::String(before.guid),
                            after_value: Value::String(guid),
                            reg_backup_path: None,
                        },
                    )
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "list_tweaks" => {
            let res = run_blocking(rt, || {
                Ok(win_tweaks::list_tweaks(&WindowsRegistryValueProvider::new()))
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "apply_single_tweak" => {
            let id: TweakId = req_arg(args, "id", "id")?;
            let enable: bool = req_arg(args, "enable", "enable")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                let reg = WindowsRegistryValueProvider::new();
                let session = st
                    .safety
                    .begin_session(format!("Tinh chỉnh: {id:?}"), create_restore_point)
                    .map_err(e2s)?;
                apply_tweak(&reg, &st.safety, session.session_id, id, enable).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "apply_tweak_preset" => {
            let preset: TweakPreset = req_arg(args, "preset", "preset")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                let reg = WindowsRegistryValueProvider::new();
                let power = WindowsPowerCfgProvider::new();
                let (session, summary) =
                    apply_preset(&reg, &power, &st.safety, preset, create_restore_point)
                        .map_err(e2s)?;
                Ok(PresetApplyResponse { session, summary })
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "list_app_gpu_preferences" => {
            let res = run_blocking(rt, || {
                win_tweaks::list_app_gpu_preferences().map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "set_app_gpu_preference" => {
            let exe_path: String = req_arg(args, "exe_path", "exePath")?;
            let preference: GpuPreferenceMode = req_arg(args, "preference", "preference")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
                win_tweaks::set_app_gpu_preference(
                    &reg,
                    &st.safety,
                    session.session_id,
                    &exe_path,
                    preference,
                )
                .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "remove_app_gpu_preference" => {
            let exe_path: String = req_arg(args, "exe_path", "exePath")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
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
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "list_audit_sessions" => {
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                let mut sessions = st.safety.list_sessions().map_err(e2s)?;
                sessions.reverse();
                Ok(sessions)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "create_manual_restore_point" => {
            let description: String = req_arg(args, "description", "description")?;
            let res = run_blocking(rt, move || {
                WindowsRestorePointProvider::new()
                    .create_restore_point(&description)
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "rollback_action" => {
            let raw: String = req_arg(args, "action_id", "actionId")?;
            let id = parse_uuid(&raw, "action id")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                st.safety
                    .rollback_action(id, &WindowsCompositeRollback::new())
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "rollback_session" => {
            let raw: String = req_arg(args, "session_id", "sessionId")?;
            let id = parse_uuid(&raw, "session id")?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                st.safety
                    .rollback_session(id, &WindowsCompositeRollback::new())
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_app_paths" => {
            let dto = app_paths_dto(state);
            serde_json::to_value(dto).map_err(e2s)
        }
        // --- v1.1 Bloatware (AppX) ---
        "list_appx_packages" => {
            let res = run_blocking(rt, || {
                WindowsAppxProvider::new().list_packages().map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "remove_appx_package" => {
            let package_full_name: String = req_arg(args, "package_full_name", "packageFullName")?;
            let name: String = req_arg(args, "name", "name")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                safe_remove_appx(&WindowsAppxProvider::new(), &package_full_name, &name)
                    .map_err(e2s)?;
                let session = st
                    .safety
                    .begin_session(format!("Bloatware: {name}"), create_restore_point)
                    .map_err(e2s)?;
                st.safety
                    .record_action(
                        session.session_id,
                        NewAction {
                            module: ModuleId::Bloatware,
                            target: name.clone(),
                            action_type: ActionType::AppxRemove,
                            risk_level: RiskLevel::Moderate,
                            description: format!("Gỡ ứng dụng cài sẵn: {name}"),
                            before_value: Value::String(package_full_name),
                            after_value: Value::String("Removed".to_string()),
                            reg_backup_path: None,
                        },
                    )
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        // --- v1.1 Scheduled Tasks ---
        "list_scheduled_tasks" => {
            let res = run_blocking(rt, || {
                WindowsScheduledTaskProvider::new().list_tasks().map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "toggle_scheduled_task" => {
            let task_path: String = req_arg(args, "task_path", "taskPath")?;
            let task_name: String = req_arg(args, "task_name", "taskName")?;
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let create_restore_point: bool =
                opt_arg(args, "create_restore_point", "createRestorePoint", false)?;
            let st = Arc::clone(state);
            let res = run_blocking(rt, move || {
                let risk_level = curated_task(&task_path, &task_name)
                    .map(|c| c.risk_level)
                    .unwrap_or(RiskLevel::Moderate);
                safe_set_task_enabled(
                    &WindowsScheduledTaskProvider::new(),
                    &task_path,
                    &task_name,
                    enabled,
                )
                .map_err(e2s)?;
                let session = st
                    .safety
                    .begin_session(format!("Tác vụ: {task_name}"), create_restore_point)
                    .map_err(e2s)?;
                st.safety
                    .record_action(
                        session.session_id,
                        NewAction {
                            module: ModuleId::StartupServices,
                            target: format!("{task_path}{task_name}"),
                            action_type: ActionType::ScheduledTaskToggle,
                            risk_level,
                            description: format!(
                                "{} tác vụ lập lịch: {task_name}",
                                if enabled { "Bật" } else { "Tắt" }
                            ),
                            before_value: serde_json::json!({
                                "task_path": task_path,
                                "task_name": task_name,
                                "enabled": !enabled,
                            }),
                            after_value: serde_json::json!({
                                "task_path": task_path,
                                "task_name": task_name,
                                "enabled": enabled,
                            }),
                            reg_backup_path: None,
                        },
                    )
                    .map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        // --- v1.1 System Specs, Display Hz & OEM Hardware (Lenovo Legion / ASUS ROG/TUF) ---
        "get_system_specs" => {
            let res = run_blocking(rt, || Ok(win_hw::get_system_specs()))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_display_refresh_info" => {
            let res = run_blocking(rt, || win_hw::get_display_refresh_info().map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "set_display_refresh_rate" => {
            let hz: u32 = req_arg(args, "hz", "hz")?;
            let res = run_blocking(rt, move || win_hw::set_display_refresh_rate(hz).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_oem_hardware_status" => {
            let res = run_blocking(rt, || Ok(win_hw::get_oem_hardware_status()))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_battery_mode" => {
            let mode: LenovoBatteryMode = req_arg(args, "mode", "mode")?;
            let res =
                run_blocking(rt, move || win_hw::lenovo_set_battery_mode(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_thermal_mode" => {
            let mode: LenovoThermalMode = req_arg(args, "mode", "mode")?;
            let res =
                run_blocking(rt, move || win_hw::lenovo_set_thermal_mode(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_overdrive" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res =
                run_blocking(rt, move || win_hw::lenovo_set_overdrive(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "asus_set_battery_limit" => {
            let limit: u32 = req_arg(args, "limit", "limit")?;
            let res =
                run_blocking(rt, move || win_hw::asus_set_battery_limit(limit).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "asus_set_performance_mode" => {
            let mode: AsusPerformanceMode = req_arg(args, "mode", "mode")?;
            let res = run_blocking(rt, move || {
                win_hw::asus_set_performance_mode(mode).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "asus_set_gpu_eco" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res = run_blocking(rt, move || win_hw::asus_set_gpu_eco(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "asus_set_overdrive" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res = run_blocking(rt, move || win_hw::asus_set_overdrive(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "install_oem_tool_winget" => {
            let winget_id: String = req_arg(args, "winget_id", "wingetId")?;
            let res =
                run_blocking(rt, move || win_hw::install_oem_tool_winget(&winget_id).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        // --- Lenovo Legion / LOQ full native controller (LLT parity) ---
        "get_lenovo_full_status" => {
            let res = run_blocking(rt, || Ok(win_lenovo::get_lenovo_full_status()))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_power_mode" => {
            let mode: LenovoPowerMode = req_arg(args, "mode", "mode")?;
            let res = run_blocking(rt, move || win_lenovo::set_power_mode(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_battery_night_charge" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res = run_blocking(rt, move || {
                win_lenovo::set_battery_night_charge(enabled).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_always_on_usb" => {
            let mode: AlwaysOnUsbMode = req_arg(args, "mode", "mode")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_always_on_usb(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_instant_boot" => {
            let mode: InstantBootMode = req_arg(args, "mode", "mode")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_instant_boot(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_flip_to_boot" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_flip_to_boot(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_hybrid_mode" => {
            let mode: HybridMode = req_arg(args, "mode", "mode")?;
            let res = run_blocking(rt, move || win_lenovo::set_hybrid_mode(mode).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_keyboard_backlight" => {
            let mode: WhiteKeyboardBacklightMode = req_arg(args, "mode", "mode")?;
            let res = run_blocking(rt, move || {
                win_lenovo::set_keyboard_backlight(mode).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_panel_logo" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_panel_logo(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_touchpad_lock" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_touchpad_lock(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_fn_lock" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res = run_blocking(rt, move || win_lenovo::set_fn_lock(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_win_key_lock" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_win_key_lock(enabled).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "turn_off_monitors" => {
            win_lenovo::turn_off_monitors();
            Ok(serde_json::json!({ "ok": true }))
        }
        "set_microphone_muted" => {
            let muted: bool = req_arg(args, "muted", "muted")?;
            let res =
                run_blocking(rt, move || win_lenovo::set_microphone_muted(muted).map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "dgpu_restart" => {
            let res = run_blocking(rt, || win_lenovo::restart_dgpu().map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "dgpu_kill_apps" => {
            let res = run_blocking(rt, || win_lenovo::kill_dgpu_apps().map_err(e2s))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_set_gpu_oc" => {
            let enabled: bool = req_arg(args, "enabled", "enabled")?;
            let core_delta_mhz: i32 = opt_arg(args, "core_delta_mhz", "coreDeltaMhz", 0)?;
            let memory_delta_mhz: i32 = opt_arg(args, "memory_delta_mhz", "memoryDeltaMhz", 0)?;
            let res = run_blocking(rt, move || {
                win_lenovo::set_gpu_oc(enabled, core_delta_mhz, memory_delta_mhz).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "get_lenovo_custom_mode" => {
            let res = run_blocking(rt, || Ok(win_lenovo::get_lenovo_custom_mode_state()))?;
            serde_json::to_value(res).map_err(e2s)
        }
        "save_apply_lenovo_custom_mode" => {
            let payload: LenovoCustomModeSavePayload = req_arg(args, "state", "state")?;
            let apply_now: bool = opt_arg(args, "apply_now", "applyNow", true)?;
            let res = run_blocking(rt, move || {
                win_lenovo::save_apply_lenovo_custom_mode(payload, apply_now).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        "lenovo_delete_custom_preset" => {
            let preset_id: String = req_arg(args, "preset_id", "presetId")?;
            let res = run_blocking(rt, move || {
                win_lenovo::delete_lenovo_custom_preset(&preset_id).map_err(e2s)
            })?;
            serde_json::to_value(res).map_err(e2s)
        }
        other => Err(format!("unknown command: {other}")),
    }
}

#[no_mangle]
pub extern "C" fn wintune_init() -> *mut c_char {
    match catch_unwind(AssertUnwindSafe(|| match ensure_initialized() {
        Ok((state, _)) => ok_ptr(serde_json::json!({
            "initialized": true,
            "version": env!("CARGO_PKG_VERSION"),
            "paths": app_paths_dto(state),
        })),
        Err(msg) => err_ptr(&msg),
    })) {
        Ok(ptr) => ptr,
        Err(payload) => err_ptr(&format!("panic in wintune_init: {}", panic_payload_msg(payload))),
    }
}

#[no_mangle]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub extern "C" fn wintune_invoke(cmd: *const c_char, args_json: *const c_char) -> *mut c_char {
    match catch_unwind(AssertUnwindSafe(|| {
        let cmd_str = match parse_c_str(cmd, "cmd") {
            Ok(s) => s,
            Err(e) => return err_ptr(&e),
        };
        let args_map = match parse_args_object(args_json) {
            Ok(m) => m,
            Err(e) => return err_ptr(&e),
        };
        match dispatch_command(cmd_str.trim(), &args_map) {
            Ok(data) => ok_ptr(data),
            Err(msg) => err_ptr(&msg),
        }
    })) {
        Ok(ptr) => ptr,
        Err(payload) => err_ptr(&format!(
            "panic in wintune_invoke: {}",
            panic_payload_msg(payload)
        )),
    }
}

#[no_mangle]
#[allow(clippy::not_unsafe_ptr_arg_deref)]
pub extern "C" fn wintune_free_string(ptr: *mut c_char) {
    let _ = catch_unwind(AssertUnwindSafe(|| {
        if !ptr.is_null() {
            unsafe {
                drop(CString::from_raw(ptr));
            }
        }
    }));
}
