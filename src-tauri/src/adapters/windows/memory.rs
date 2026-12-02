//! Memory optimizer: lists top processes, trims Working Sets, optionally
//! purges the standby list, and drives threshold-based auto cleaning.

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessesToUpdate, System};

use crate::adapters::windows::telemetry::TelemetrySnapshot;
use crate::core::models::CoreError;
use crate::core::uac::{UacProvider, WindowsUacProvider};

/// Processes that must never be trimmed (critical system, security, or self).
pub const PROTECTED_PROCESSES: &[&str] = &[
    "system",
    "secure system",
    "idle",
    "system interrupts",
    "registry",
    "vmmem",
    "vmmemwsl",
    "smss.exe",
    "csrss.exe",
    "wininit.exe",
    "services.exe",
    "lsass.exe",
    "lsaiso.exe",
    "winlogon.exe",
    "fontdrvhost.exe",
    "dwm.exe",
    "svchost.exe",
    "audiodg.exe",
    "msmpeng.exe",
    "nissrv.exe",
    "securityhealthservice.exe",
    "memory compression",
    "wintune.exe",
    "wintunestudio.exe",
    "wintune-studio.exe",
];

/// Lowercases, trims, and strips a trailing `.exe` so names compare uniformly.
fn normalize_process_name(name: &str) -> String {
    let lower = name.trim().to_ascii_lowercase();
    match lower.strip_suffix(".exe") {
        Some(stem) => stem.to_string(),
        None => lower,
    }
}

/// Case-insensitive check, works with or without the `.exe` suffix.
pub fn is_protected_process(name: &str) -> bool {
    let normalized = normalize_process_name(name);
    if normalized.is_empty() {
        return false;
    }
    PROTECTED_PROCESSES
        .iter()
        .any(|p| normalize_process_name(p) == normalized)
}

/// Memory usage of one process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProcessMemInfo {
    pub pid: u32,
    pub name: String,
    pub memory_mb: u64,
    pub is_protected: bool,
}

/// Auto-clean settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoCleanConfig {
    pub enabled: bool,
    /// Trigger when free RAM percentage drops below this value.
    pub threshold_free_pct: f32,
    /// Trigger when free RAM (MB) drops below this value. `0` disables this check.
    pub threshold_free_mb: u64,
    /// Minimum seconds between two automatic cleans.
    pub cooldown_secs: u64,
}

impl Default for AutoCleanConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            threshold_free_pct: 15.0,
            threshold_free_mb: 1024,
            cooldown_secs: 300,
        }
    }
}

impl AutoCleanConfig {
    pub const MIN_COOLDOWN_SECS: u64 = 30;
    pub const MAX_THRESHOLD_PCT: f32 = 90.0;

    /// Requires `cooldown_secs >= 30` and `0.0 < threshold_free_pct <= 90.0`.
    pub fn validate(&self) -> Result<(), CoreError> {
        if self.cooldown_secs < Self::MIN_COOLDOWN_SECS {
            return Err(CoreError::Validation(format!(
                "cooldown_secs must be >= {} (got {})",
                Self::MIN_COOLDOWN_SECS,
                self.cooldown_secs
            )));
        }
        let pct = self.threshold_free_pct;
        if !pct.is_finite() || pct <= 0.0 || pct > Self::MAX_THRESHOLD_PCT {
            return Err(CoreError::Validation(format!(
                "threshold_free_pct must be in (0, {}] (got {})",
                Self::MAX_THRESHOLD_PCT,
                pct
            )));
        }
        Ok(())
    }
}

/// Result of one memory optimization pass.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryCleanResult {
    pub before_available_mb: u64,
    pub after_available_mb: u64,
    pub freed_mb: i64,
    pub trimmed_processes: u32,
    pub skipped_protected: u32,
    pub standby_purged: bool,
    pub warnings: Vec<String>,
}

/// Hides the OS calls behind a trait so tests can use a mock.
pub trait MemoryOptimizerProvider: Send + Sync {
    /// Returns the processes using the most memory, largest first.
    fn top_processes(
        &self,
        limit: usize,
        include_protected: bool,
    ) -> Result<Vec<ProcessMemInfo>, CoreError>;

    /// Trims Working Sets of non-protected processes; optionally purges standby list.
    fn optimize_memory(&self, purge_standby: bool) -> Result<MemoryCleanResult, CoreError>;
}

const BYTES_PER_MB: u64 = 1024 * 1024;

fn bytes_to_mb(bytes: u64) -> u64 {
    bytes / BYTES_PER_MB
}

fn signed_delta_mb(before: u64, after: u64) -> i64 {
    let a = i64::try_from(after).unwrap_or(i64::MAX);
    let b = i64::try_from(before).unwrap_or(i64::MAX);
    a.saturating_sub(b)
}

fn collect_top_processes(limit: usize, include_protected: bool) -> Vec<ProcessMemInfo> {
    if limit == 0 {
        return Vec::new();
    }
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    let mut rows: Vec<(u64, ProcessMemInfo)> = sys
        .processes()
        .values()
        .map(|p| {
            let name = p.name().to_string_lossy().into_owned();
            let bytes = p.memory();
            let info = ProcessMemInfo {
                pid: p.pid().as_u32(),
                is_protected: is_protected_process(&name),
                name,
                memory_mb: bytes_to_mb(bytes),
            };
            (bytes, info)
        })
        .filter(|(_, info)| include_protected || !info.is_protected)
        .collect();

    rows.sort_by(|(ba, a), (bb, b)| bb.cmp(ba).then_with(|| a.pid.cmp(&b.pid)));
    rows.truncate(limit);
    rows.into_iter().map(|(_, info)| info).collect()
}

/// Real implementation: `sysinfo` + Win32 (`K32EmptyWorkingSet`, `NtSetSystemInformation`).
#[derive(Debug, Clone, Copy, Default)]
pub struct WindowsMemoryOptimizer;

impl WindowsMemoryOptimizer {
    pub fn new() -> Self {
        Self
    }
}

impl MemoryOptimizerProvider for WindowsMemoryOptimizer {
    fn top_processes(
        &self,
        limit: usize,
        include_protected: bool,
    ) -> Result<Vec<ProcessMemInfo>, CoreError> {
        Ok(collect_top_processes(limit, include_protected))
    }

    fn optimize_memory(&self, purge_standby: bool) -> Result<MemoryCleanResult, CoreError> {
        optimize_memory_impl(purge_standby)
    }
}

#[cfg(windows)]
fn optimize_memory_impl(purge_standby: bool) -> Result<MemoryCleanResult, CoreError> {
    let _ = win::enable_privilege("SeDebugPrivilege");
    let is_admin = WindowsUacProvider::new().is_elevated().unwrap_or(false);

    let mut sys = System::new();
    sys.refresh_memory();
    let before_available_mb = bytes_to_mb(sys.available_memory());

    sys.refresh_processes(ProcessesToUpdate::All, true);
    let own_pid = std::process::id();

    let mut result = MemoryCleanResult {
        before_available_mb,
        ..MemoryCleanResult::default()
    };
    let mut access_denied: u32 = 0;
    let mut other_failures: u32 = 0;

    for (pid, process) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let name = process.name().to_string_lossy();
        if pid_u32 == 0 || pid_u32 == 4 || pid_u32 == own_pid || is_protected_process(&name) {
            result.skipped_protected = result.skipped_protected.saturating_add(1);
            continue;
        }
        match win::empty_working_set(pid_u32) {
            Ok(()) => result.trimmed_processes = result.trimmed_processes.saturating_add(1),
            Err(code) if code == win::ERROR_ACCESS_DENIED_CODE => {
                access_denied = access_denied.saturating_add(1)
            }
            Err(_) => other_failures = other_failures.saturating_add(1),
        }
    }

    if access_denied > 0 {
        if is_admin {
            result.skipped_protected = result.skipped_protected.saturating_add(access_denied);
            tracing::debug!(
                "Skipped {access_denied} Windows protected (PPL) process(es) during working-set trim"
            );
        } else {
            result.warnings.push(format!(
                "Bỏ qua {access_denied} tiến trình hệ thống không đủ quyền (mở bằng quyền Administrator để tối ưu sâu hơn)."
            ));
        }
    }
    if other_failures > 0 {
        tracing::debug!("Skipped {other_failures} exited or transient process(es) during memory trim");
    }

    if purge_standby {
        match win::enable_privilege("SeProfileSingleProcessPrivilege") {
            Ok(()) => match win::purge_standby_list() {
                Ok(()) => result.standby_purged = true,
                Err(win::PurgeError::PrivilegeNotHeld) => result.warnings.push(
                    "Chưa thể dọn Standby List: cần quyền Administrator (SeProfileSingleProcessPrivilege)."
                        .to_string(),
                ),
                Err(win::PurgeError::Other(msg)) => result
                    .warnings
                    .push(format!("Chưa thể dọn Standby List: {msg}")),
            },
            Err(win::PrivilegeError::NotHeld) => result.warnings.push(
                "Chưa thể dọn Standby List: cần quyền Administrator (SeProfileSingleProcessPrivilege)."
                    .to_string(),
            ),
            Err(win::PrivilegeError::Api { api, code }) => result.warnings.push(format!(
                "Chưa thể dọn Standby List: {api} thất bại (mã {code}): {}",
                win::win32_message(code)
            )),
        }
    }

    sys.refresh_memory();
    result.after_available_mb = bytes_to_mb(sys.available_memory());
    result.freed_mb = signed_delta_mb(result.before_available_mb, result.after_available_mb);
    Ok(result)
}

#[cfg(not(windows))]
fn optimize_memory_impl(_purge_standby: bool) -> Result<MemoryCleanResult, CoreError> {
    Err(CoreError::PermissionDenied(
        "memory optimization is only supported on Windows".to_string(),
    ))
}

#[cfg(windows)]
mod win {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, ERROR_ACCESS_DENIED, ERROR_NOT_ALL_ASSIGNED, HANDLE, LUID,
    };
    use windows_sys::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
    use windows_sys::Win32::System::ProcessStatus::K32EmptyWorkingSet;
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_QUOTA,
    };

    pub const ERROR_ACCESS_DENIED_CODE: u32 = ERROR_ACCESS_DENIED;

    /// SystemMemoryListInformation.
    const SYSTEM_MEMORY_LIST_INFORMATION: i32 = 80;
    /// MemoryPurgeStandbyList command.
    const MEMORY_PURGE_STANDBY_LIST: i32 = 4;
    const STATUS_PRIVILEGE_NOT_HELD: i32 = 0xC000_0061_u32 as i32;
    const STATUS_ACCESS_DENIED: i32 = 0xC000_0022_u32 as i32;

    type NtSetSystemInformationFn = unsafe extern "system" fn(i32, *const c_void, u32) -> i32;

    pub enum PrivilegeError {
        NotHeld,
        Api { api: &'static str, code: u32 },
    }

    pub enum PurgeError {
        PrivilegeNotHeld,
        Other(String),
    }

    pub fn win32_message(code: u32) -> String {
        std::io::Error::from_raw_os_error(code as i32).to_string()
    }

    fn wide_null(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    fn last_error() -> u32 {
        // SAFETY: `GetLastError` only reads this thread's last-error value.
        unsafe { GetLastError() }
    }

    /// Owns a Win32 handle and closes it on drop.
    struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: the handle was returned by a successful Win32 open call,
                // is owned exclusively by this wrapper, and is closed exactly once.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    /// Trims the Working Set of `pid`. Returns the Win32 error code on failure.
    pub fn empty_working_set(pid: u32) -> Result<(), u32> {
        // SAFETY: `OpenProcess` takes plain values only; a null return is
        // handled below and never dereferenced.
        let raw = unsafe {
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, 0, pid)
        };
        if raw.is_null() {
            return Err(last_error());
        }
        let handle = OwnedHandle(raw);

        // SAFETY: `handle.0` is a valid process handle opened with
        // PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA, as required.
        let ok = unsafe { K32EmptyWorkingSet(handle.0) };
        if ok == 0 {
            return Err(last_error());
        }
        Ok(())
    }

    /// Enables `privilege` on the current process token.
    pub fn enable_privilege(privilege: &str) -> Result<(), PrivilegeError> {
        let mut token: HANDLE = std::ptr::null_mut();
        // SAFETY: `GetCurrentProcess` returns a pseudo-handle that needs no
        // closing; `token` is a valid out-pointer for the duration of the call.
        let ok = unsafe {
            OpenProcessToken(
                GetCurrentProcess(),
                TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
                &mut token,
            )
        };
        if ok == 0 {
            return Err(PrivilegeError::Api {
                api: "OpenProcessToken",
                code: last_error(),
            });
        }
        let token = OwnedHandle(token);

        let name = wide_null(privilege);
        let mut luid = LUID {
            LowPart: 0,
            HighPart: 0,
        };
        // SAFETY: `name` is a NUL-terminated UTF-16 buffer alive for the call;
        // a null system name means the local system; `luid` is a valid out-pointer.
        let ok = unsafe { LookupPrivilegeValueW(std::ptr::null(), name.as_ptr(), &mut luid) };
        if ok == 0 {
            return Err(PrivilegeError::Api {
                api: "LookupPrivilegeValueW",
                code: last_error(),
            });
        }

        let tp = TOKEN_PRIVILEGES {
            PrivilegeCount: 1,
            Privileges: [LUID_AND_ATTRIBUTES {
                Luid: luid,
                Attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        // SAFETY: `token.0` is a valid token handle with TOKEN_ADJUST_PRIVILEGES;
        // `tp` lives for the call; previous-state pointers are null with length 0,
        // which the API allows.
        let ok = unsafe {
            AdjustTokenPrivileges(
                token.0,
                0,
                &tp,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        let err = last_error();
        if ok == 0 {
            return Err(PrivilegeError::Api {
                api: "AdjustTokenPrivileges",
                code: err,
            });
        }
        if err == ERROR_NOT_ALL_ASSIGNED {
            return Err(PrivilegeError::NotHeld);
        }
        Ok(())
    }

    /// Calls `NtSetSystemInformation(SystemMemoryListInformation, MemoryPurgeStandbyList)`.
    pub fn purge_standby_list() -> Result<(), PurgeError> {
        let module_name = wide_null("ntdll.dll");
        // SAFETY: `module_name` is a NUL-terminated UTF-16 buffer alive for the
        // call; ntdll.dll is always loaded, and the null case is handled.
        let module = unsafe { GetModuleHandleW(module_name.as_ptr()) };
        if module.is_null() {
            return Err(PurgeError::Other(format!(
                "GetModuleHandleW(ntdll.dll) failed (code {})",
                last_error()
            )));
        }

        // SAFETY: `module` is a valid module handle; the name is a static
        // NUL-terminated ANSI string.
        let proc_addr = unsafe { GetProcAddress(module, b"NtSetSystemInformation\0".as_ptr()) };
        let Some(raw_fn) = proc_addr else {
            return Err(PurgeError::Other(format!(
                "GetProcAddress(NtSetSystemInformation) failed (code {})",
                last_error()
            )));
        };

        // SAFETY: `NtSetSystemInformation` is exported by ntdll with the
        // signature NTSTATUS(SYSTEM_INFORMATION_CLASS, PVOID, ULONG) using the
        // `system` ABI; both types are function pointers of equal size.
        let nt_set: NtSetSystemInformationFn = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, NtSetSystemInformationFn>(
                raw_fn,
            )
        };

        let command: i32 = MEMORY_PURGE_STANDBY_LIST;
        // SAFETY: `command` is a live i32 whose address and exact size are passed;
        // the kernel only reads it during the call.
        let status = unsafe {
            nt_set(
                SYSTEM_MEMORY_LIST_INFORMATION,
                (&command as *const i32).cast::<c_void>(),
                std::mem::size_of::<i32>() as u32,
            )
        };

        match status {
            s if s >= 0 => Ok(()),
            STATUS_PRIVILEGE_NOT_HELD | STATUS_ACCESS_DENIED => Err(PurgeError::PrivilegeNotHeld),
            s => Err(PurgeError::Other(format!(
                "NtSetSystemInformation returned NTSTATUS 0x{:08X}",
                s as u32
            ))),
        }
    }
}

/// Threshold-based auto cleaner with a cooldown.
#[derive(Debug, Clone, PartialEq)]
pub struct MemoryAutoCleaner {
    pub config: AutoCleanConfig,
    pub last_clean_epoch: Option<u64>,
}

impl MemoryAutoCleaner {
    pub fn new(config: AutoCleanConfig) -> Self {
        Self {
            config,
            last_clean_epoch: None,
        }
    }

    /// True when enabled, config valid, cooldown elapsed, and free RAM is below a threshold.
    pub fn should_trigger(&self, snap: &TelemetrySnapshot, now_epoch_secs: u64) -> bool {
        self.should_trigger_values(snap.ram_available_mb, snap.ram_total_mb, now_epoch_secs)
    }

    fn should_trigger_values(&self, available_mb: u64, total_mb: u64, now_epoch_secs: u64) -> bool {
        if !self.config.enabled || self.config.validate().is_err() || total_mb == 0 {
            return false;
        }
        if let Some(last) = self.last_clean_epoch {
            // A clock moved backwards (`now < last`) is treated as cooldown elapsed.
            if let Some(elapsed) = now_epoch_secs.checked_sub(last) {
                if elapsed < self.config.cooldown_secs {
                    return false;
                }
            }
        }
        let free_pct = (available_mb as f64 / total_mb as f64) * 100.0;
        let below_pct = free_pct < f64::from(self.config.threshold_free_pct);
        let below_mb = self.config.threshold_free_mb > 0 && available_mb < self.config.threshold_free_mb;
        below_pct || below_mb
    }

    /// Runs a Working Set trim (no standby purge) when `should_trigger` is true.
    pub fn maybe_clean(
        &mut self,
        provider: &dyn MemoryOptimizerProvider,
        snap: &TelemetrySnapshot,
        now_epoch_secs: u64,
    ) -> Result<Option<MemoryCleanResult>, CoreError> {
        if !self.config.enabled {
            return Ok(None);
        }
        self.config.validate()?;
        if !self.should_trigger(snap, now_epoch_secs) {
            return Ok(None);
        }
        // Record the attempt first so a failing provider cannot cause a retry storm.
        self.last_clean_epoch = Some(now_epoch_secs);
        provider.optimize_memory(false).map(Some)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protected_names_case_and_exe_insensitive() {
        assert!(is_protected_process("lsass.exe"));
        assert!(is_protected_process("LSASS"));
        assert!(is_protected_process("System"));
        assert!(is_protected_process("system.exe"));
        assert!(is_protected_process("Memory Compression"));
        assert!(is_protected_process("WinTuneStudio.EXE"));
        assert!(!is_protected_process("chrome.exe"));
        assert!(!is_protected_process(""));
    }

    #[test]
    fn config_validation() {
        assert!(AutoCleanConfig::default().validate().is_ok());
        let bad_cooldown = AutoCleanConfig {
            cooldown_secs: 29,
            ..AutoCleanConfig::default()
        };
        assert!(bad_cooldown.validate().is_err());
        for pct in [0.0_f32, -1.0, 90.1, f32::NAN] {
            let cfg = AutoCleanConfig {
                threshold_free_pct: pct,
                ..AutoCleanConfig::default()
            };
            assert!(cfg.validate().is_err(), "pct {pct} should be rejected");
        }
        let edge = AutoCleanConfig {
            threshold_free_pct: 90.0,
            cooldown_secs: 30,
            ..AutoCleanConfig::default()
        };
        assert!(edge.validate().is_ok());
    }

    #[test]
    fn trigger_logic_and_cooldown() {
        let mut cleaner = MemoryAutoCleaner::new(AutoCleanConfig {
            enabled: true,
            threshold_free_pct: 20.0,
            threshold_free_mb: 0,
            cooldown_secs: 60,
        });
        assert!(cleaner.should_trigger_values(1000, 16000, 1000));
        assert!(!cleaner.should_trigger_values(8000, 16000, 1000));
        assert!(!cleaner.should_trigger_values(1000, 0, 1000));

        cleaner.last_clean_epoch = Some(1000);
        assert!(!cleaner.should_trigger_values(1000, 16000, 1030));
        assert!(cleaner.should_trigger_values(1000, 16000, 1060));

        cleaner.config.enabled = false;
        assert!(!cleaner.should_trigger_values(1000, 16000, 5000));
    }

    #[test]
    fn trigger_by_absolute_mb() {
        let cleaner = MemoryAutoCleaner::new(AutoCleanConfig {
            enabled: true,
            threshold_free_pct: 1.0,
            threshold_free_mb: 2048,
            cooldown_secs: 30,
        });
        assert!(cleaner.should_trigger_values(2000, 64000, 0));
        assert!(!cleaner.should_trigger_values(4000, 64000, 0));
    }

    #[test]
    fn signed_delta() {
        assert_eq!(signed_delta_mb(100, 150), 50);
        assert_eq!(signed_delta_mb(150, 100), -50);
    }
}
