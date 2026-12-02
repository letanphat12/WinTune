//! Live telemetry (CPU, RAM, disk I/O, battery, power plan) with < 1% CPU overhead.
//!
//! A single `WindowsTelemetryProvider` keeps `sysinfo::System`/`Disks` alive across
//! samples so each `sample()` only refreshes the minimum required data.

use std::path::PathBuf;
use std::time::Instant;

use serde::{Deserialize, Serialize};
use sysinfo::{Disks, ProcessRefreshKind, ProcessesToUpdate, System};

use crate::core::models::CoreError;

const MB: u64 = 1024 * 1024;
const GB_F64: f64 = 1024.0 * 1024.0 * 1024.0;
const POWER_PLAN_TTL_SECS: u64 = 10;

/// One telemetry tick sent to the UI.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TelemetrySnapshot {
    pub timestamp_ms: i64,
    pub ram_total_mb: u64,
    pub ram_in_use_mb: u64,
    pub ram_standby_mb: u64,
    pub ram_modified_mb: u64,
    pub ram_available_mb: u64,
    pub cpu_usage_pct: f32,
    pub cpu_freq_mhz: u64,
    pub disk_read_kbps: u64,
    pub disk_write_kbps: u64,
    pub system_drive_free_gb: f64,
    pub process_count: usize,
    pub battery_percent: Option<u8>,
    pub is_charging: Option<bool>,
    pub power_plan_name: String,
}

/// Source of live telemetry samples.
pub trait TelemetryProvider: Send + Sync {
    fn sample(&mut self) -> Result<TelemetrySnapshot, CoreError>;
}

/// Memory figures in bytes (+ optional process count from `GetPerformanceInfo`).
struct MemoryInfo {
    total: u64,
    available: u64,
    standby: u64,
    modified: u64,
    process_count: Option<usize>,
}

/// Reusable telemetry provider; create once, call `sample()` every ~1000 ms.
pub struct WindowsTelemetryProvider {
    system: System,
    disks: Disks,
    last_sample: Instant,
    power_plan_cached_at: Option<Instant>,
    power_plan_name: String,
    cpu_freq_mhz: u64,
    system_mount: PathBuf,
}

fn process_refresh_kind() -> ProcessRefreshKind {
    ProcessRefreshKind::nothing().with_disk_usage()
}

impl WindowsTelemetryProvider {
    pub fn new() -> Self {
        let mut system = System::new();
        // Baseline for CPU usage and per-process disk deltas.
        system.refresh_cpu_usage();
        system.refresh_cpu_frequency();
        system.refresh_processes_specifics(ProcessesToUpdate::All, true, process_refresh_kind());
        let cpu_freq_mhz = system.cpus().first().map_or(0, |c| c.frequency());

        Self {
            system,
            disks: Disks::new_with_refreshed_list(),
            last_sample: Instant::now(),
            power_plan_cached_at: None,
            power_plan_name: String::new(),
            cpu_freq_mhz,
            system_mount: platform::system_mount_point(),
        }
    }

    fn refresh_power_plan(&mut self, now: Instant) {
        let stale = self
            .power_plan_cached_at
            .map_or(true, |t| now.duration_since(t).as_secs() >= POWER_PLAN_TTL_SECS);
        if stale {
            self.power_plan_name = platform::active_power_plan_name().unwrap_or_else(|e| {
                tracing::debug!(error = %e, "cannot read active power plan");
                "Unknown".to_string()
            });
            self.power_plan_cached_at = Some(now);
        }
    }

    fn system_drive_free_gb(&mut self) -> f64 {
        let target = self.system_mount.as_path();
        self.disks
            .list_mut()
            .iter_mut()
            .find(|d| d.mount_point() == target)
            .map_or(0.0, |d| {
                let _ = d.refresh();
                d.available_space() as f64 / GB_F64
            })
    }
}

impl Default for WindowsTelemetryProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl TelemetryProvider for WindowsTelemetryProvider {
    fn sample(&mut self) -> Result<TelemetrySnapshot, CoreError> {
        let now = Instant::now();
        let elapsed = now.duration_since(self.last_sample).as_secs_f64().max(0.001);
        self.last_sample = now;

        self.system.refresh_cpu_usage();
        self.system
            .refresh_processes_specifics(ProcessesToUpdate::All, true, process_refresh_kind());

        let (read_bytes, written_bytes) =
            self.system.processes().values().fold((0u64, 0u64), |(r, w), p| {
                let u = p.disk_usage();
                (r.saturating_add(u.read_bytes), w.saturating_add(u.written_bytes))
            });

        let mem = platform::read_memory(&mut self.system)?;
        let process_count = mem.process_count.unwrap_or_else(|| self.system.processes().len());
        let (battery_percent, is_charging) = platform::battery();
        self.refresh_power_plan(now);
        let system_drive_free_gb = self.system_drive_free_gb();

        Ok(TelemetrySnapshot {
            timestamp_ms: chrono::Utc::now().timestamp_millis(),
            ram_total_mb: mem.total / MB,
            ram_in_use_mb: mem.total.saturating_sub(mem.available) / MB,
            ram_standby_mb: mem.standby / MB,
            ram_modified_mb: mem.modified / MB,
            ram_available_mb: mem.available / MB,
            cpu_usage_pct: self.system.global_cpu_usage(),
            cpu_freq_mhz: self.cpu_freq_mhz,
            disk_read_kbps: (read_bytes as f64 / 1024.0 / elapsed) as u64,
            disk_write_kbps: (written_bytes as f64 / 1024.0 / elapsed) as u64,
            system_drive_free_gb,
            process_count,
            battery_percent,
            is_charging,
            power_plan_name: self.power_plan_name.clone(),
        })
    }
}

#[cfg(windows)]
mod platform {
    use std::mem;
    use std::path::PathBuf;
    use std::ptr;

    use sysinfo::System;
    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{
        GetLastError, LocalFree, ERROR_MORE_DATA, ERROR_SUCCESS,
    };
    use windows_sys::Win32::System::Power::{
        GetSystemPowerStatus, PowerGetActiveScheme, PowerReadFriendlyName, SYSTEM_POWER_STATUS,
    };
    use windows_sys::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    use super::MemoryInfo;
    use crate::core::models::CoreError;

    fn win32_error(api: &str, code: u32) -> CoreError {
        CoreError::Win32 {
            api: api.to_string(),
            code,
            message: std::io::Error::from_raw_os_error(code as i32).to_string(),
        }
    }

    fn last_error(api: &str) -> CoreError {
        // SAFETY: GetLastError has no preconditions; reads thread-local error code.
        let code = unsafe { GetLastError() };
        win32_error(api, code)
    }

    pub(super) fn system_mount_point() -> PathBuf {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_string());
        PathBuf::from(format!("{drive}\\"))
    }

    pub(super) fn read_memory(_system: &mut System) -> Result<MemoryInfo, CoreError> {
        // SAFETY: MEMORYSTATUSEX is plain-old-data; all-zero bytes is a valid value.
        let mut status: MEMORYSTATUSEX = unsafe { mem::zeroed() };
        status.dwLength = mem::size_of::<MEMORYSTATUSEX>() as u32;
        // SAFETY: `status` is a valid, writable struct with dwLength set to its size.
        if unsafe { GlobalMemoryStatusEx(&mut status) } == 0 {
            return Err(last_error("GlobalMemoryStatusEx"));
        }

        // SAFETY: PERFORMANCE_INFORMATION is plain-old-data; all-zero bytes is valid.
        let mut perf: PERFORMANCE_INFORMATION = unsafe { mem::zeroed() };
        let cb = mem::size_of::<PERFORMANCE_INFORMATION>() as u32;
        perf.cb = cb;
        // SAFETY: `perf` is valid and writable; `cb` equals its exact size.
        if unsafe { GetPerformanceInfo(&mut perf, cb) } == 0 {
            return Err(last_error("GetPerformanceInfo"));
        }

        // Approximation without admin/NtQuerySystemInformation:
        // standby ~ system cache bounded by available; remainder treated as modified.
        let cache = (perf.SystemCache as u64).saturating_mul(perf.PageSize as u64);
        let standby = cache.min(status.ullAvailPhys);
        Ok(MemoryInfo {
            total: status.ullTotalPhys,
            available: status.ullAvailPhys,
            standby,
            modified: cache.saturating_sub(standby),
            process_count: Some(perf.ProcessCount as usize),
        })
    }

    pub(super) fn battery() -> (Option<u8>, Option<bool>) {
        const FLAG_CHARGING: u8 = 8;
        const FLAG_NO_BATTERY: u8 = 128;
        const FLAG_UNKNOWN: u8 = 255;

        // SAFETY: SYSTEM_POWER_STATUS is plain-old-data; all-zero bytes is valid.
        let mut st: SYSTEM_POWER_STATUS = unsafe { mem::zeroed() };
        // SAFETY: `st` is a valid, writable SYSTEM_POWER_STATUS.
        if unsafe { GetSystemPowerStatus(&mut st) } == 0 {
            return (None, None);
        }
        if st.BatteryFlag == FLAG_UNKNOWN || st.BatteryFlag & FLAG_NO_BATTERY != 0 {
            return (None, None);
        }
        let pct = (st.BatteryLifePercent <= 100).then_some(st.BatteryLifePercent);
        (pct, Some(st.BatteryFlag & FLAG_CHARGING != 0))
    }

    pub(super) fn active_power_plan_name() -> Result<String, CoreError> {
        let mut guid_ptr: *mut GUID = ptr::null_mut();
        // SAFETY: null root key means default; `guid_ptr` is a valid out-pointer.
        let rc = unsafe { PowerGetActiveScheme(ptr::null_mut(), &mut guid_ptr) };
        if rc != ERROR_SUCCESS || guid_ptr.is_null() {
            return Err(win32_error("PowerGetActiveScheme", rc));
        }
        let result = read_friendly_name(guid_ptr);
        // SAFETY: `guid_ptr` was allocated by PowerGetActiveScheme (LocalAlloc) and is freed once.
        unsafe {
            LocalFree(guid_ptr.cast());
        }
        result
    }

    fn read_friendly_name(guid: *const GUID) -> Result<String, CoreError> {
        let mut size: u32 = 0;
        // SAFETY: `guid` is valid; null buffer with valid `size` pointer queries required size.
        let rc = unsafe {
            PowerReadFriendlyName(
                ptr::null_mut(),
                guid,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                &mut size,
            )
        };
        if (rc != ERROR_SUCCESS && rc != ERROR_MORE_DATA) || size == 0 {
            return Err(win32_error("PowerReadFriendlyName", rc));
        }

        let mut buf = vec![0u8; size as usize];
        // SAFETY: `buf` has exactly `size` writable bytes; `guid` remains valid.
        let rc = unsafe {
            PowerReadFriendlyName(
                ptr::null_mut(),
                guid,
                ptr::null(),
                ptr::null(),
                buf.as_mut_ptr(),
                &mut size,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(win32_error("PowerReadFriendlyName", rc));
        }

        let len = (size as usize).min(buf.len());
        let wide: Vec<u16> = buf[..len]
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        Ok(String::from_utf16_lossy(&wide))
    }
}

#[cfg(not(windows))]
mod platform {
    use std::path::PathBuf;

    use sysinfo::System;

    use super::MemoryInfo;
    use crate::core::models::CoreError;

    pub(super) fn system_mount_point() -> PathBuf {
        PathBuf::from("/")
    }

    pub(super) fn read_memory(system: &mut System) -> Result<MemoryInfo, CoreError> {
        system.refresh_memory();
        Ok(MemoryInfo {
            total: system.total_memory(),
            available: system.available_memory(),
            standby: 0,
            modified: 0,
            process_count: None,
        })
    }

    pub(super) fn battery() -> (Option<u8>, Option<bool>) {
        (None, None)
    }

    pub(super) fn active_power_plan_name() -> Result<String, CoreError> {
        Ok("N/A".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sample_returns_sane_values() {
        let mut p = WindowsTelemetryProvider::new();
        let s = p.sample().expect("sample");
        assert!(s.ram_total_mb > 0);
        assert!(s.ram_available_mb <= s.ram_total_mb);
        assert!(s.cpu_usage_pct >= 0.0);
        assert!(s.process_count > 0);
    }
}
