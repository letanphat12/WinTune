//! Windows junk scanner / cleaner (T04-C).
//!
//! - `scan_junk` is a dry-run: it only counts files and bytes.
//! - `clean_junk` only deletes the *contents* of each `target_root`, never the root itself.

use std::collections::HashSet;
use std::env;
use std::fs::{self, FileType, Metadata};
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessesToUpdate, System};

use crate::core::cancellation::CancellationToken;
use crate::core::models::{CoreError, RiskLevel};

const MAX_SAMPLE_PATHS: usize = 5;
const BROWSER_PROCESSES: [&str; 3] = ["chrome.exe", "msedge.exe", "firefox.exe"];
const ERROR_SHARING_VIOLATION: i32 = 32;
const ERROR_LOCK_VIOLATION: i32 = 33;
const ERROR_DIR_NOT_EMPTY: i32 = 145;

// ---------------------------------------------------------------------------
// Public models
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum JunkCategoryId {
    WindowsTemp,
    WindowsUpdateCache,
    DirectXShaderCache,
    BrowserCache,
    RecycleBin,
    CrashDumpsLogs,
}

impl JunkCategoryId {
    pub const ALL: [Self; 6] = [
        Self::WindowsTemp,
        Self::WindowsUpdateCache,
        Self::DirectXShaderCache,
        Self::BrowserCache,
        Self::RecycleBin,
        Self::CrashDumpsLogs,
    ];

    fn label(self) -> &'static str {
        match self {
            Self::WindowsTemp => "Tệp tạm Windows",
            Self::WindowsUpdateCache => "Bộ nhớ đệm Windows Update",
            Self::DirectXShaderCache => "Bộ nhớ đệm DirectX Shader",
            Self::BrowserCache => "Bộ nhớ đệm trình duyệt",
            Self::RecycleBin => "Thùng rác",
            Self::CrashDumpsLogs => "Crash dump & nhật ký lỗi",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Self::WindowsTemp => "Tệp tạm của người dùng và hệ thống, an toàn để xóa.",
            Self::WindowsUpdateCache => "Gói cập nhật đã tải về; Windows sẽ tải lại nếu cần.",
            Self::DirectXShaderCache => "Shader đã biên dịch; sẽ được tạo lại khi chạy game/ứng dụng.",
            Self::BrowserCache => "Cache của Chrome, Edge, Firefox; không ảnh hưởng mật khẩu hay lịch sử.",
            Self::RecycleBin => "Các tệp trong Thùng rác sẽ bị xóa vĩnh viễn.",
            Self::CrashDumpsLogs => "Bản ghi lỗi và crash dump, chỉ hữu ích khi gỡ lỗi.",
        }
    }

    fn risk_level(self) -> RiskLevel {
        match self {
            Self::WindowsUpdateCache | Self::RecycleBin => RiskLevel::Moderate,
            _ => RiskLevel::Safe,
        }
    }

    fn requires_admin(self) -> bool {
        matches!(self, Self::WindowsUpdateCache | Self::CrashDumpsLogs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JunkScanItem {
    pub category: JunkCategoryId,
    pub label: String,
    pub description: String,
    pub risk_level: RiskLevel,
    pub file_count: u64,
    pub total_bytes: u64,
    pub requires_admin: bool,
    pub browser_running_warning: Option<String>,
    pub sample_paths: Vec<PathBuf>,
    pub target_roots: Vec<PathBuf>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanReport {
    pub deleted_files: u64,
    pub freed_bytes: u64,
    pub skipped_locked: u64,
    pub errors: Vec<String>,
    pub cancelled: bool,
}

// ---------------------------------------------------------------------------
// Category paths
// ---------------------------------------------------------------------------

/// Root folders per category. `Default` is empty (for tests); `from_env` reads the real environment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CategoryPaths {
    pub windows_temp: Vec<PathBuf>,
    pub windows_update_cache: Vec<PathBuf>,
    pub directx_shader_cache: Vec<PathBuf>,
    pub browser_cache: Vec<PathBuf>,
    pub recycle_bin: Vec<PathBuf>,
    pub crash_dumps_logs: Vec<PathBuf>,
}

impl CategoryPaths {
    pub fn from_env() -> Self {
        let temp = env_path("TEMP");
        let local_app_data = env_path("LOCALAPPDATA");
        let system_root = env_path("SystemRoot");
        let system_drive = system_root
            .as_deref()
            .and_then(|root| root.ancestors().last())
            .map(Path::to_path_buf);

        let local = |rel: &str| local_app_data.as_ref().map(|base| base.join(rel));
        let sys = |rel: &str| system_root.as_ref().map(|base| base.join(rel));

        Self {
            windows_temp: existing([temp.clone(), sys("Temp")]),
            windows_update_cache: existing([sys(r"SoftwareDistribution\Download")]),
            directx_shader_cache: existing([
                local("D3DSCache"),
                local(r"NVIDIA\DXCache"),
                local(r"AMD\DxCache"),
            ]),
            browser_cache: existing([
                local(r"Google\Chrome\User Data\Default\Cache"),
                local(r"Google\Chrome\User Data\Default\Code Cache"),
                local(r"Microsoft\Edge\User Data\Default\Cache"),
                local(r"Microsoft\Edge\User Data\Default\Code Cache"),
                local(r"Mozilla\Firefox\Profiles"),
            ]),
            recycle_bin: existing([system_drive.map(|drive| drive.join("$Recycle.Bin"))]),
            crash_dumps_logs: existing([
                local("CrashDumps"),
                sys("Minidump"),
                sys("LiveKernelReports"),
            ]),
        }
    }

    fn roots(&self, category: JunkCategoryId) -> &[PathBuf] {
        match category {
            JunkCategoryId::WindowsTemp => &self.windows_temp,
            JunkCategoryId::WindowsUpdateCache => &self.windows_update_cache,
            JunkCategoryId::DirectXShaderCache => &self.directx_shader_cache,
            JunkCategoryId::BrowserCache => &self.browser_cache,
            JunkCategoryId::RecycleBin => &self.recycle_bin,
            JunkCategoryId::CrashDumpsLogs => &self.crash_dumps_logs,
        }
    }
}

fn env_path(key: &str) -> Option<PathBuf> {
    env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

fn existing<const N: usize>(candidates: [Option<PathBuf>; N]) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    candidates
        .into_iter()
        .flatten()
        .filter(|path| path.is_dir() && seen.insert(path.clone()))
        .collect()
}

// ---------------------------------------------------------------------------
// Browser process detection
// ---------------------------------------------------------------------------

pub trait BrowserProcessChecker: Send + Sync {
    fn running_browsers(&self) -> Vec<String>;
}

#[derive(Debug, Default, Clone, Copy)]
pub struct SysinfoBrowserChecker;

impl BrowserProcessChecker for SysinfoBrowserChecker {
    fn running_browsers(&self) -> Vec<String> {
        let mut system = System::new();
        system.refresh_processes(ProcessesToUpdate::All, true);

        BROWSER_PROCESSES
            .iter()
            .filter(|browser| {
                system
                    .processes()
                    .values()
                    .any(|process| process.name().eq_ignore_ascii_case(browser))
            })
            .map(|browser| (*browser).to_string())
            .collect()
    }
}

fn browser_warning(checker: &dyn BrowserProcessChecker) -> Option<String> {
    let running = checker.running_browsers();
    (!running.is_empty()).then(|| {
        format!(
            "Trình duyệt đang chạy: {}. Hãy đóng trình duyệt trước khi dọn để tránh tệp bị khóa.",
            running.join(", ")
        )
    })
}

// ---------------------------------------------------------------------------
// Scan (dry-run)
// ---------------------------------------------------------------------------

#[derive(Default)]
struct ScanStats {
    file_count: u64,
    total_bytes: u64,
    sample_paths: Vec<PathBuf>,
}

pub fn scan_junk(
    paths: &CategoryPaths,
    browser_checker: &dyn BrowserProcessChecker,
    cancel: &CancellationToken,
) -> Result<Vec<JunkScanItem>, CoreError> {
    let mut items = Vec::with_capacity(JunkCategoryId::ALL.len());

    for category in JunkCategoryId::ALL {
        cancel.check()?;

        let target_roots = paths.roots(category).to_vec();
        let mut stats = ScanStats::default();
        for root in &target_roots {
            scan_root(root, &mut stats, cancel)?;
        }

        let browser_running_warning = if category == JunkCategoryId::BrowserCache {
            browser_warning(browser_checker)
        } else {
            None
        };

        items.push(JunkScanItem {
            category,
            label: category.label().to_string(),
            description: category.description().to_string(),
            risk_level: category.risk_level(),
            file_count: stats.file_count,
            total_bytes: stats.total_bytes,
            requires_admin: category.requires_admin(),
            browser_running_warning,
            sample_paths: stats.sample_paths,
            target_roots,
        });
    }

    Ok(items)
}

/// Walks iteratively and does not follow symlinks/junctions; unreadable directories are skipped.
fn scan_root(root: &Path, stats: &mut ScanStats, cancel: &CancellationToken) -> Result<(), CoreError> {
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        cancel.check()?;
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };

        for entry in entries.flatten() {
            cancel.check()?;
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let path = entry.path();

            if file_type.is_dir() {
                stack.push(path);
                continue;
            }

            let size = if file_type.is_file() {
                entry.metadata().map(|meta| meta.len()).unwrap_or(0)
            } else {
                0
            };
            stats.file_count += 1;
            stats.total_bytes = stats.total_bytes.saturating_add(size);
            if stats.sample_paths.len() < MAX_SAMPLE_PATHS {
                stats.sample_paths.push(path);
            }
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Clean
// ---------------------------------------------------------------------------

/// Internal signal: the user cancelled, stop safely.
struct Cancelled;

pub fn clean_junk(
    items: &[JunkScanItem],
    selected: &[JunkCategoryId],
    cancel: &CancellationToken,
) -> Result<CleanReport, CoreError> {
    let selected: HashSet<JunkCategoryId> = selected.iter().copied().collect();
    let mut report = CleanReport::default();

    for item in items.iter().filter(|item| selected.contains(&item.category)) {
        for root in &item.target_roots {
            if !is_safe_root(root) {
                report
                    .errors
                    .push(format!("{}: thư mục gốc không hợp lệ, bỏ qua", root.display()));
                continue;
            }
            if clean_children(root, &mut report, cancel).is_err() {
                report.cancelled = true;
                return Ok(report);
            }
        }
    }

    Ok(report)
}

/// Rejects relative paths and filesystem roots (e.g. `C:\`) so a whole drive can never be wiped.
fn is_safe_root(root: &Path) -> bool {
    root.is_absolute() && root.parent().is_some()
}

/// Deletes every entry *inside* `dir`; `dir` itself is kept.
fn clean_children(dir: &Path, report: &mut CleanReport, cancel: &CancellationToken) -> Result<(), Cancelled> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(err) => {
            record_error(report, dir, &err);
            return Ok(());
        }
    };

    for entry in entries {
        if cancel.is_cancelled() {
            return Err(Cancelled);
        }
        match entry {
            Ok(entry) => remove_entry(&entry.path(), entry.file_type(), entry.metadata(), report, cancel)?,
            Err(err) => record_error(report, dir, &err),
        }
    }

    Ok(())
}

fn remove_entry(
    path: &Path,
    file_type: io::Result<FileType>,
    metadata: io::Result<Metadata>,
    report: &mut CleanReport,
    cancel: &CancellationToken,
) -> Result<(), Cancelled> {
    let file_type = match file_type {
        Ok(file_type) => file_type,
        Err(err) => {
            record_error(report, path, &err);
            return Ok(());
        }
    };

    if file_type.is_dir() {
        clean_children(path, report, cancel)?;
        if let Err(err) = fs::remove_dir(path) {
            record_error(report, path, &err);
        }
    } else if file_type.is_symlink() {
        // Only remove the link itself; never follow it to the target.
        match fs::remove_file(path).or_else(|_| fs::remove_dir(path)) {
            Ok(()) => report.deleted_files += 1,
            Err(err) => record_error(report, path, &err),
        }
    } else {
        let size = metadata.map(|meta| meta.len()).unwrap_or(0);
        match fs::remove_file(path) {
            Ok(()) => {
                report.deleted_files += 1;
                report.freed_bytes = report.freed_bytes.saturating_add(size);
            }
            Err(err) => record_error(report, path, &err),
        }
    }

    Ok(())
}

fn record_error(report: &mut CleanReport, path: &Path, err: &io::Error) {
    if err.kind() == io::ErrorKind::NotFound || err.raw_os_error() == Some(ERROR_DIR_NOT_EMPTY) {
        // Already gone, or the folder still holds locked files (already counted).
        return;
    }
    if is_locked(err) {
        report.skipped_locked += 1;
    } else {
        report.errors.push(format!("{}: {err}", path.display()));
    }
}

fn is_locked(err: &io::Error) -> bool {
    err.kind() == io::ErrorKind::PermissionDenied
        || matches!(
            err.raw_os_error(),
            Some(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION)
        )
}
