//! Startup item discovery and toggling: Registry Run/RunOnce, Startup folders, Scheduled Tasks.

use serde::{Deserialize, Serialize};

use crate::core::models::{CoreError, RiskLevel};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StartupSource {
    RegistryHkcu,
    RegistryHklm,
    StartupFolder,
    ScheduledTask,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartupItem {
    pub id: String,
    pub name: String,
    pub command: String,
    pub location: String,
    pub source: StartupSource,
    pub enabled: bool,
    pub risk_level: RiskLevel,
    pub impact_note: String,
}

pub trait StartupProvider: Send + Sync {
    fn list_startup_items(&self) -> Result<Vec<StartupItem>, CoreError>;
    fn set_startup_enabled(&self, item: &StartupItem, enabled: bool) -> Result<(), CoreError>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct WindowsStartupProvider;

impl WindowsStartupProvider {
    pub fn new() -> Self {
        Self
    }
}

fn platform_error(msg: impl Into<String>) -> CoreError {
    CoreError::Validation(msg.into())
}

#[cfg(windows)]
impl StartupProvider for WindowsStartupProvider {
    fn list_startup_items(&self) -> Result<Vec<StartupItem>, CoreError> {
        let mut items = imp::registry_items();
        items.extend(imp::startup_folder_items());
        items.extend(imp::scheduled_task_items()?);
        Ok(items)
    }

    fn set_startup_enabled(&self, item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        match item.source {
            StartupSource::RegistryHkcu | StartupSource::RegistryHklm => {
                imp::set_registry_enabled(item, enabled)
            }
            StartupSource::StartupFolder => imp::set_folder_enabled(item, enabled),
            StartupSource::ScheduledTask => imp::set_task_enabled(item, enabled),
        }
    }
}

#[cfg(not(windows))]
impl StartupProvider for WindowsStartupProvider {
    fn list_startup_items(&self) -> Result<Vec<StartupItem>, CoreError> {
        Ok(Vec::new())
    }

    fn set_startup_enabled(&self, _item: &StartupItem, _enabled: bool) -> Result<(), CoreError> {
        Err(platform_error("startup management is only supported on Windows"))
    }
}

#[cfg(windows)]
mod imp {
    use std::collections::HashSet;
    use std::env;
    use std::fs;
    use std::os::windows::process::CommandExt;
    use std::path::{Path, PathBuf};
    use std::process::Command;

    use super::{platform_error, StartupItem, StartupSource};
    use crate::core::models::{CoreError, RiskLevel};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const RUN_SUBKEYS: [&str; 2] = [
        r"Software\Microsoft\Windows\CurrentVersion\Run",
        r"Software\Microsoft\Windows\CurrentVersion\RunOnce",
    ];
    const APPROVED_RUN: &str =
        r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
    const APPROVED_ENABLED: &str = "020000000000000000000000";
    const APPROVED_DISABLED: &str = "030000000000000000000000";
    const STARTUP_SUBDIR: &str = r"Microsoft\Windows\Start Menu\Programs\Startup";
    const DISABLED_DIR: &str = "WinTuneDisabled";
    const MS_TASK_PREFIX: &str = r"\microsoft\windows\";
    const ADVANCED_KEYWORDS: [&str; 4] = ["security", "defender", "driver", "audio"];

    // Column indices of `schtasks /Query /FO CSV /V` (index-based to survive localized headers).
    const COL_TASK_NAME: usize = 1;
    const COL_STATUS: usize = 3;
    const COL_TASK_TO_RUN: usize = 8;
    const COL_STATE: usize = 11;

    fn run_hidden(program: &str, args: &[&str]) -> Result<String, CoreError> {
        let output = Command::new(program)
            .args(args)
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| platform_error(format!("failed to launch {program}: {e}")))?;

        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).into_owned())
        } else {
            Err(platform_error(format!(
                "{program} failed ({}): {}",
                output.status,
                String::from_utf8_lossy(&output.stderr).trim()
            )))
        }
    }

    fn classify(source: StartupSource, name: &str, command: &str) -> (RiskLevel, &'static str) {
        let haystack = format!("{name} {command}").to_lowercase();
        if ADVANCED_KEYWORDS.iter().any(|k| haystack.contains(k)) {
            return (
                RiskLevel::Advanced,
                "Thành phần bảo mật, driver hoặc âm thanh; chỉ tắt khi bạn hiểu rõ.",
            );
        }
        match source {
            StartupSource::RegistryHkcu => (
                RiskLevel::Safe,
                "Ứng dụng người dùng hiện tại; tắt giúp đăng nhập nhanh hơn.",
            ),
            StartupSource::StartupFolder => (
                RiskLevel::Safe,
                "Phím tắt trong thư mục Startup; có thể bật lại bất kỳ lúc nào.",
            ),
            StartupSource::RegistryHklm => (
                RiskLevel::Moderate,
                "Áp dụng cho mọi tài khoản trên máy; cần quyền Administrator.",
            ),
            StartupSource::ScheduledTask => (
                RiskLevel::Moderate,
                "Tác vụ lập lịch khi khởi động; tắt có thể ảnh hưởng cập nhật hoặc đồng bộ app.",
            ),
        }
    }

    fn make_item(
        source: StartupSource,
        name: String,
        command: String,
        location: String,
        enabled: bool,
    ) -> StartupItem {
        let (risk_level, note) = classify(source, &name, &command);
        StartupItem {
            id: format!("{source:?}|{location}|{name}"),
            name,
            command,
            location,
            source,
            enabled,
            risk_level,
            impact_note: note.to_string(),
        }
    }

    // ---------------------------------------------------------------- Registry

    fn parse_reg_line(line: &str) -> Option<(String, String)> {
        let line = line.strip_prefix("    ")?;
        let type_at = line.find("    REG_")?;
        let name = line[..type_at].to_string();
        let data = line[type_at + 4..]
            .split_once("    ")
            .map_or("", |(_, data)| data);
        Some((name, data.trim().to_string()))
    }

    fn query_values(key: &str) -> Result<Vec<(String, String)>, CoreError> {
        let out = run_hidden("reg.exe", &["query", key])?;
        Ok(out.lines().filter_map(parse_reg_line).collect())
    }

    /// StartupApproved: first byte even (0x02/0x06) = enabled, odd (0x03/0x01) = disabled.
    fn approved_flag_enabled(hex: &str) -> bool {
        hex.get(..2)
            .and_then(|b| u8::from_str_radix(b, 16).ok())
            .map_or(true, |b| b & 1 == 0)
    }

    pub fn registry_items() -> Vec<StartupItem> {
        let mut items = Vec::new();
        for (hive, source) in [
            ("HKCU", StartupSource::RegistryHkcu),
            ("HKLM", StartupSource::RegistryHklm),
        ] {
            let approved = query_values(&format!(r"{hive}\{APPROVED_RUN}")).unwrap_or_default();
            for subkey in RUN_SUBKEYS {
                let key = format!(r"{hive}\{subkey}");
                let Ok(values) = query_values(&key) else {
                    continue;
                };
                for (name, command) in values {
                    if name.is_empty() || name.starts_with('(') {
                        continue; // unnamed / (Default) value
                    }
                    let enabled = approved
                        .iter()
                        .find(|(n, _)| n.eq_ignore_ascii_case(&name))
                        .map_or(true, |(_, hex)| approved_flag_enabled(hex));
                    items.push(make_item(source, name, command, key.clone(), enabled));
                }
            }
        }
        items
    }

    pub fn set_registry_enabled(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        let hive = item
            .location
            .split('\\')
            .next()
            .filter(|h| matches!(*h, "HKCU" | "HKLM"))
            .ok_or_else(|| platform_error(format!("invalid registry location: {}", item.location)))?;
        let key = format!(r"{hive}\{APPROVED_RUN}");
        let data = if enabled { APPROVED_ENABLED } else { APPROVED_DISABLED };
        run_hidden(
            "reg.exe",
            &["add", &key, "/v", &item.name, "/t", "REG_BINARY", "/d", data, "/f"],
        )
        .map(|_| ())
    }

    // ---------------------------------------------------------- Startup folder

    fn startup_dirs() -> Vec<PathBuf> {
        ["APPDATA", "PROGRAMDATA"]
            .iter()
            .filter_map(|var| env::var_os(var))
            .map(|base| PathBuf::from(base).join(STARTUP_SUBDIR))
            .collect()
    }

    fn collect_folder(dir: &Path, enabled: bool, items: &mut Vec<StartupItem>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let file_name = entry.file_name().to_string_lossy().into_owned();
            if !path.is_file() || file_name.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let name = path
                .file_stem()
                .map_or_else(|| file_name.clone(), |s| s.to_string_lossy().into_owned());
            let location = path.display().to_string();
            items.push(make_item(
                StartupSource::StartupFolder,
                name,
                location.clone(),
                location,
                enabled,
            ));
        }
    }

    pub fn startup_folder_items() -> Vec<StartupItem> {
        let mut items = Vec::new();
        for dir in startup_dirs() {
            collect_folder(&dir, true, &mut items);
            collect_folder(&dir.join(DISABLED_DIR), false, &mut items);
        }
        items
    }

    pub fn set_folder_enabled(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        let current = PathBuf::from(&item.location);
        let invalid = || platform_error(format!("invalid startup path: {}", item.location));
        let file_name = current.file_name().ok_or_else(invalid)?;
        let parent = current.parent().ok_or_else(invalid)?;
        let in_disabled = parent
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case(DISABLED_DIR));

        if enabled != in_disabled {
            return Ok(()); // already in the requested state
        }

        let target_dir = if enabled {
            parent.parent().ok_or_else(invalid)?.to_path_buf()
        } else {
            parent.join(DISABLED_DIR)
        };
        fs::create_dir_all(&target_dir)
            .map_err(|e| platform_error(format!("cannot create {}: {e}", target_dir.display())))?;

        let target = target_dir.join(file_name);
        if target.exists() {
            return Err(platform_error(format!("target already exists: {}", target.display())));
        }
        fs::rename(&current, &target).map_err(|e| {
            platform_error(format!(
                "cannot move {} -> {}: {e}",
                current.display(),
                target.display()
            ))
        })
    }

    // --------------------------------------------------------- Scheduled tasks

    fn parse_csv_line(line: &str) -> Vec<String> {
        let mut fields = Vec::new();
        let mut field = String::new();
        let mut in_quotes = false;
        let mut chars = line.chars().peekable();
        while let Some(c) = chars.next() {
            match c {
                '"' if in_quotes && chars.peek() == Some(&'"') => {
                    field.push('"');
                    chars.next();
                }
                '"' => in_quotes = !in_quotes,
                ',' if !in_quotes => fields.push(std::mem::take(&mut field)),
                _ => field.push(c),
            }
        }
        fields.push(field);
        fields
    }

    pub fn scheduled_task_items() -> Result<Vec<StartupItem>, CoreError> {
        let out = run_hidden("schtasks.exe", &["/Query", "/FO", "CSV", "/V"])?;
        let mut rows = out
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(parse_csv_line);
        let Some(header) = rows.next() else {
            return Ok(Vec::new());
        };

        let mut seen = HashSet::new();
        let mut items = Vec::new();
        for row in rows {
            if row == header {
                continue; // header repeated per task folder
            }
            let (Some(path), Some(command)) = (row.get(COL_TASK_NAME), row.get(COL_TASK_TO_RUN))
            else {
                continue;
            };
            if path.to_ascii_lowercase().starts_with(MS_TASK_PREFIX) || !seen.insert(path.clone()) {
                continue;
            }
            let disabled = [COL_STATUS, COL_STATE]
                .iter()
                .filter_map(|&i| row.get(i))
                .any(|v| v.eq_ignore_ascii_case("disabled"));
            let name = path.rsplit('\\').next().unwrap_or(path).to_string();
            items.push(make_item(
                StartupSource::ScheduledTask,
                name,
                command.clone(),
                path.clone(),
                !disabled,
            ));
        }
        Ok(items)
    }

    pub fn set_task_enabled(item: &StartupItem, enabled: bool) -> Result<(), CoreError> {
        let flag = if enabled { "/ENABLE" } else { "/DISABLE" };
        run_hidden("schtasks.exe", &["/Change", "/TN", &item.location, flag]).map(|_| ())
    }
}
