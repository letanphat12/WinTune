//! Scheduled Tasks Manager: lists curated telemetry/background scheduled tasks
//! and allows safe enable/disable with strict path sanitization & rollback support.

use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::core::models::{CoreError, RiskLevel};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Copy)]
pub struct CuratedTask {
    pub task_path: &'static str,
    pub task_name: &'static str,
    pub display_name: &'static str,
    pub risk_level: RiskLevel,
    pub description: &'static str,
}

pub const CURATED_TASKS: &[CuratedTask] = &[
    CuratedTask {
        task_path: r"\Microsoft\Windows\Application Experience\",
        task_name: "Microsoft Compatibility Appraiser",
        display_name: "Compatibility Appraiser (Telemetry)",
        risk_level: RiskLevel::Safe,
        description: "Quét ứng dụng nền và gửi dữ liệu tương thích/telemetry về Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Application Experience\",
        task_name: "ProgramDataUpdater",
        display_name: "Program Data Updater",
        risk_level: RiskLevel::Safe,
        description: "Thu thập thông tin telemetry ứng dụng trong ProgramData.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Application Experience\",
        task_name: "StartupAppTask",
        display_name: "Startup App Telemetry",
        risk_level: RiskLevel::Safe,
        description: "Quét danh sách ứng dụng khởi động để gửi báo cáo về Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Customer Experience Improvement Program\",
        task_name: "Consolidator",
        display_name: "CEIP Consolidator",
        risk_level: RiskLevel::Safe,
        description: "Tổng hợp dữ liệu Chương trình Cải thiện Trải nghiệm Khách hàng (CEIP).",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Customer Experience Improvement Program\",
        task_name: "UsbCeip",
        display_name: "USB Telemetry (UsbCeip)",
        risk_level: RiskLevel::Safe,
        description: "Thu thập thống kê thiết bị USB gửi về Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Autochk\",
        task_name: "Proxy",
        display_name: "Autochk Proxy Telemetry",
        risk_level: RiskLevel::Safe,
        description: "Gửi dữ liệu SQM/telemetry sau khi chạy Autochk.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\DiskDiagnostic\",
        task_name: "Microsoft-Windows-DiskDiagnosticDataCollector",
        display_name: "Disk Diagnostic Telemetry",
        risk_level: RiskLevel::Safe,
        description: "Gửi báo cáo chẩn đoán ổ đĩa/S.M.A.R.T. về Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Feedback\Siuf\",
        task_name: "DmClient",
        display_name: "Feedback DmClient",
        risk_level: RiskLevel::Safe,
        description: "Thu thập phản hồi SIUF/Feedback định kỳ.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Feedback\Siuf\",
        task_name: "DmClientOnScenarioDownload",
        display_name: "Feedback Scenario Download",
        risk_level: RiskLevel::Safe,
        description: "Tải kịch bản khảo sát phản hồi Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Windows Error Reporting\",
        task_name: "QueueReporting",
        display_name: "Windows Error Reporting Queue",
        risk_level: RiskLevel::Safe,
        description: "Định kỳ gửi báo cáo crash/lỗi về máy chủ Microsoft.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Maps\",
        task_name: "MapsToastTask",
        display_name: "Maps Toast Notifications",
        risk_level: RiskLevel::Safe,
        description: "Thông báo cập nhật ứng dụng Windows Maps.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Maps\",
        task_name: "MapsUpdateTask",
        display_name: "Maps Background Update",
        risk_level: RiskLevel::Safe,
        description: "Tự tải cập nhật bản đồ ngoại tuyến khi không dùng.",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Power Efficiency Diagnostics\",
        task_name: "AnalyzeSystem",
        display_name: "Power Efficiency Diagnostics",
        risk_level: RiskLevel::Moderate,
        description: "Chạy phân tích hiệu suất năng lượng nền (tiêu tốn chút CPU khi rảnh).",
    },
    CuratedTask {
        task_path: r"\Microsoft\Windows\Shell\",
        task_name: "FamilySafetyMonitor",
        display_name: "Family Safety Monitor",
        risk_level: RiskLevel::Safe,
        description: "Theo dõi tính năng kiểm soát phụ huynh Microsoft Family.",
    },
];

pub fn validate_task_segment(s: &str, label: &str) -> Result<(), CoreError> {
    let trimmed = s.trim();
    if trimmed.is_empty() || trimmed.len() > 260 {
        return Err(CoreError::Validation(format!("{label} không hợp lệ: `{s}`")));
    }
    if trimmed
        .chars()
        .any(|c| matches!(c, '\'' | '"' | ';' | '`' | '$' | '\n' | '\r' | '\0'))
    {
        return Err(CoreError::Validation(format!(
            "{label} chứa ký tự không an toàn: `{s}`"
        )));
    }
    Ok(())
}

pub fn curated_task(task_path: &str, task_name: &str) -> Option<&'static CuratedTask> {
    let norm_path = if task_path.ends_with('\\') {
        task_path.to_string()
    } else {
        format!("{task_path}\\")
    };
    CURATED_TASKS.iter().find(|t| {
        t.task_path.eq_ignore_ascii_case(&norm_path)
            && t.task_name.eq_ignore_ascii_case(task_name.trim())
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScheduledTaskItem {
    pub id: String,
    pub task_path: String,
    pub task_name: String,
    pub display_name: String,
    pub state: String,
    pub enabled: bool,
    pub risk_level: RiskLevel,
    pub description: String,
}

pub trait ScheduledTaskProvider: Send + Sync {
    fn list_tasks(&self) -> Result<Vec<ScheduledTaskItem>, CoreError>;
    fn set_task_enabled(
        &self,
        task_path: &str,
        task_name: &str,
        enabled: bool,
    ) -> Result<(), CoreError>;
}

pub fn safe_set_task_enabled<P: ScheduledTaskProvider>(
    provider: &P,
    task_path: &str,
    task_name: &str,
    enabled: bool,
) -> Result<(), CoreError> {
    validate_task_segment(task_path, "task_path")?;
    validate_task_segment(task_name, "task_name")?;
    provider.set_task_enabled(task_path.trim(), task_name.trim(), enabled)
}

#[derive(Debug, Deserialize)]
struct RawTask {
    #[serde(rename = "TaskPath")]
    task_path: Option<String>,
    #[serde(rename = "TaskName")]
    task_name: Option<String>,
    #[serde(rename = "State")]
    state: Option<String>,
}

pub fn parse_scheduled_tasks_json(raw: &str) -> Result<Vec<ScheduledTaskItem>, CoreError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let val: serde_json::Value = serde_json::from_str(trimmed)?;
    let rows: Vec<RawTask> = match val {
        serde_json::Value::Array(_) => serde_json::from_value(val)?,
        serde_json::Value::Object(_) => vec![serde_json::from_value(val)?],
        _ => Vec::new(),
    };

    let mut out = Vec::new();
    for r in rows {
        let task_path = r.task_path.unwrap_or_default();
        let task_name = r.task_name.unwrap_or_default();
        if task_path.is_empty() || task_name.is_empty() {
            continue;
        }
        let Some(cur) = curated_task(&task_path, &task_name) else {
            continue;
        };
        let state = r.state.unwrap_or_else(|| "Unknown".to_string());
        let enabled = !state.eq_ignore_ascii_case("Disabled");
        out.push(ScheduledTaskItem {
            id: format!("{task_path}{task_name}"),
            task_path,
            task_name,
            display_name: cur.display_name.to_string(),
            state,
            enabled,
            risk_level: cur.risk_level,
            description: cur.description.to_string(),
        });
    }
    out.sort_by(|a, b| {
        a.display_name
            .to_ascii_lowercase()
            .cmp(&b.display_name.to_ascii_lowercase())
    });
    Ok(out)
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsScheduledTaskProvider;

impl WindowsScheduledTaskProvider {
    pub fn new() -> Self {
        Self
    }
}

fn run_ps(script: &str) -> Result<std::process::Output, CoreError> {
    let mut cmd = Command::new("powershell.exe");
    cmd.args(["-NoProfile", "-NonInteractive", "-Command", script]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd.output()?)
}

impl ScheduledTaskProvider for WindowsScheduledTaskProvider {
    fn list_tasks(&self) -> Result<Vec<ScheduledTaskItem>, CoreError> {
        let script = concat!(
            "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; ",
            "Get-ScheduledTask -TaskPath '\\Microsoft\\Windows\\*' -ErrorAction SilentlyContinue ",
            "| Select-Object TaskPath, TaskName, @{Name='State';Expression={$_.State.ToString()}} ",
            "| ConvertTo-Json -Compress"
        );
        let out = run_ps(script)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(CoreError::System(format!(
                "Get-ScheduledTask thất bại: {err}"
            )));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        parse_scheduled_tasks_json(&stdout)
    }

    fn set_task_enabled(
        &self,
        task_path: &str,
        task_name: &str,
        enabled: bool,
    ) -> Result<(), CoreError> {
        validate_task_segment(task_path, "task_path")?;
        validate_task_segment(task_name, "task_name")?;
        let verb = if enabled {
            "Enable-ScheduledTask"
        } else {
            "Disable-ScheduledTask"
        };
        let norm_path = if task_path.ends_with('\\') {
            task_path.to_string()
        } else {
            format!("{task_path}\\")
        };
        let script = format!(
            "{verb} -TaskPath '{norm_path}' -TaskName '{task_name}' -ErrorAction Stop | Out-Null"
        );
        let out = run_ps(&script)?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if err.to_ascii_lowercase().contains("access is denied") {
                return Err(CoreError::PermissionDenied(format!(
                    "Cần quyền Administrator để thay đổi tác vụ `{task_name}`: {err}"
                )));
            }
            return Err(CoreError::System(format!(
                "Không thể cập nhật tác vụ `{task_name}`: {err}"
            )));
        }
        Ok(())
    }
}
