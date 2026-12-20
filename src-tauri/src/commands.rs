//! Pure Rust shared application state, DTOs, and rollback composite executor for `wintune_core`.

use std::sync::{Arc, Mutex};

use serde::Serialize;

use crate::adapters::windows::memory::{AutoCleanConfig, MemoryAutoCleaner};
use crate::adapters::windows::power::WindowsPowerCfgProvider;
use crate::adapters::windows::services::{
    safe_set_start_mode, ServiceStartMode, WindowsServiceProvider,
};
use crate::adapters::windows::startup::{StartupItem, StartupProvider, WindowsStartupProvider};
use crate::adapters::windows::tasks::{safe_set_task_enabled, WindowsScheduledTaskProvider};
use crate::adapters::windows::telemetry::{TelemetrySnapshot, WindowsTelemetryProvider};
use crate::adapters::windows::tweaks::{TweaksRollbackExecutor, WindowsRegistryValueProvider};
use crate::core::cancellation::CancellationToken;
use crate::core::health::QuickHealthReport;
use crate::core::models::{ActionType, CoreError, OperationSummary};
use crate::core::paths::AppPaths;
use crate::safety::{
    ActionRecord, RollbackExecutor, SafetyManager, SessionRecord, WindowsRegExeProvider,
    WindowsRestorePointProvider,
};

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
            ActionType::ScheduledTaskToggle => {
                let obj = action.before_value.as_object().ok_or_else(|| {
                    CoreError::Validation("rollback: task before_value không hợp lệ".into())
                })?;
                let task_path = obj
                    .get("task_path")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        CoreError::Validation("rollback: thiếu task_path".into())
                    })?;
                let task_name = obj
                    .get("task_name")
                    .and_then(serde_json::Value::as_str)
                    .ok_or_else(|| {
                        CoreError::Validation("rollback: thiếu task_name".into())
                    })?;
                let enabled = obj
                    .get("enabled")
                    .and_then(serde_json::Value::as_bool)
                    .ok_or_else(|| {
                        CoreError::Validation("rollback: thiếu enabled cho scheduled task".into())
                    })?;
                safe_set_task_enabled(&WindowsScheduledTaskProvider::new(), task_path, task_name, enabled)
            }
            other => Err(CoreError::Validation(format!(
                "rollback không hỗ trợ loại thao tác {other:?}"
            ))),
        }
    }
}
