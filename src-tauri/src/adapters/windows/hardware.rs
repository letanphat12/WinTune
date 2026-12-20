//! Hardware & Laptop OEM Control:
//! - System Specs (Registry + WMI fallback)
//! - Universal Display Refresh Rate switcher (Win32 `EnumDisplaySettingsW` / `ChangeDisplaySettingsExW`)
//! - Native Lenovo Legion / LOQ control (`\\.\EnergyDrv` IOCTL `0x831020F8` + `LENOVO_GAMEZONE_DATA` WMI)
//! - Native ASUS ROG / TUF control (`\\.\ATKACPI` IOCTL `0x0022240C` DSTS/DEVS)
//! - Whitelisted OEM Alternative Hub (`winget`)

use std::process::Command;

use serde::{Deserialize, Serialize};
use sysinfo::System;

use crate::core::models::CoreError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Lenovo & ASUS verified protocol constants
// ---------------------------------------------------------------------------

pub const LENOVO_IOCTL_BATTERY_CHARGE_MODE: u32 = 0x8310_20F8;

pub const ASUS_IOCTL_ATKACPI: u32 = 0x0022_240C;
pub const ASUS_METHOD_DSTS: u32 = 0x5354_5344; // "DSTS"
pub const ASUS_METHOD_DEVS: u32 = 0x5356_4544; // "DEVS"

pub const ASUS_DEVID_PERF_MODE: u32 = 0x0012_0075;
pub const ASUS_DEVID_VIVOBOOK_MODE: u32 = 0x0011_0019;
pub const ASUS_DEVID_BATTERY_LIMIT: u32 = 0x0012_0057;
pub const ASUS_DEVID_GPU_ECO_ROG: u32 = 0x0009_0020;
pub const ASUS_DEVID_SCREEN_OVERDRIVE: u32 = 0x0005_0019;

// ---------------------------------------------------------------------------
// Domain DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DetectedOem {
    Lenovo,
    Asus,
    Hp,
    Dell,
    Acer,
    Msi,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SystemSpecs {
    pub manufacturer: String,
    pub model: String,
    pub bios_version: String,
    pub os_name: String,
    pub os_build: String,
    pub cpu_name: String,
    pub gpu_names: Vec<String>,
    pub total_ram_gb: f64,
    pub detected_oem: DetectedOem,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayRefreshInfo {
    pub width: u32,
    pub height: u32,
    pub current_hz: u32,
    pub supported_hz: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LenovoBatteryMode {
    Normal,
    Conservation,
    RapidCharge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LenovoThermalMode {
    Quiet,
    Balanced,
    Performance,
}

impl LenovoThermalMode {
    pub fn to_wmi_code(self) -> u32 {
        match self {
            LenovoThermalMode::Quiet => 1,
            LenovoThermalMode::Balanced => 2,
            LenovoThermalMode::Performance => 3,
        }
    }

    pub fn from_wmi_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(LenovoThermalMode::Quiet),
            2 => Some(LenovoThermalMode::Balanced),
            3 => Some(LenovoThermalMode::Performance),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LenovoStatus {
    pub battery_supported: bool,
    pub battery_mode: Option<LenovoBatteryMode>,
    pub gamezone_supported: bool,
    pub thermal_mode: Option<LenovoThermalMode>,
    pub overdrive_supported: bool,
    pub overdrive_enabled: Option<bool>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AsusPerformanceMode {
    Balanced,
    Turbo,
    Silent,
}

impl AsusPerformanceMode {
    pub fn to_acpi_code(self) -> u32 {
        match self {
            AsusPerformanceMode::Balanced => 0,
            AsusPerformanceMode::Turbo => 1,
            AsusPerformanceMode::Silent => 2,
        }
    }

    pub fn from_acpi_code(code: u32) -> Option<Self> {
        match code {
            0 => Some(AsusPerformanceMode::Balanced),
            1 => Some(AsusPerformanceMode::Turbo),
            2 => Some(AsusPerformanceMode::Silent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AsusStatus {
    pub acpi_supported: bool,
    pub battery_limit_supported: bool,
    pub battery_limit_pct: Option<u32>,
    pub performance_supported: bool,
    pub performance_mode: Option<AsusPerformanceMode>,
    pub gpu_eco_supported: bool,
    pub gpu_eco_enabled: Option<bool>,
    pub overdrive_supported: bool,
    pub overdrive_enabled: Option<bool>,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OemToolEntry {
    pub winget_id: String,
    pub name: String,
    pub oem: DetectedOem,
    pub description: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OemHardwareStatus {
    pub specs: SystemSpecs,
    pub display: Option<DisplayRefreshInfo>,
    pub lenovo: LenovoStatus,
    pub asus: AsusStatus,
    pub recommended_tools: Vec<OemToolEntry>,
}

// ---------------------------------------------------------------------------
// Pure protocol helpers (unit-testable without real OEM hardware)
// ---------------------------------------------------------------------------

pub fn detect_oem(manufacturer: &str, model: &str) -> DetectedOem {
    let combined = format!("{manufacturer} {model}").to_ascii_lowercase();
    if combined.contains("lenovo") || combined.contains("legion") || combined.contains("loq") {
        DetectedOem::Lenovo
    } else if combined.contains("asus")
        || combined.contains("rog")
        || combined.contains("tuf")
        || combined.contains("asustek")
    {
        DetectedOem::Asus
    } else if combined.contains("hp") || combined.contains("hewlett") || combined.contains("omen") {
        DetectedOem::Hp
    } else if combined.contains("dell") || combined.contains("alienware") {
        DetectedOem::Dell
    } else if combined.contains("acer")
        || combined.contains("predator")
        || combined.contains("nitro")
    {
        DetectedOem::Acer
    } else if combined.contains("msi") || combined.contains("micro-star") {
        DetectedOem::Msi
    } else {
        DetectedOem::Other
    }
}

/// Parses raw `uint32` returned by `\\.\EnergyDrv` IOCTL `0x831020F8` with input `0xFF`.
/// Matches `LenovoLegionToolkit`'s `BatteryFeature.FromInternalAsync`:
/// byte-swap first, then bit 17 = charging (bit 26 = RapidCharge else Normal), else bit 29 = Conservation.
pub fn lenovo_parse_battery_state(raw: u32) -> Result<LenovoBatteryMode, CoreError> {
    let s = raw.swap_bytes();
    if ((s >> 17) & 1) != 0 {
        if ((s >> 26) & 1) != 0 {
            Ok(LenovoBatteryMode::RapidCharge)
        } else {
            Ok(LenovoBatteryMode::Normal)
        }
    } else if ((s >> 29) & 1) != 0 {
        Ok(LenovoBatteryMode::Conservation)
    } else {
        Err(CoreError::System(format!(
            "Trạng thái pin Lenovo không xác định (raw=0x{raw:08X})"
        )))
    }
}

/// Returns the sequence of IOCTL command values to transition Lenovo battery mode.
/// Matches `LenovoLegionToolkit`'s `BatteryFeature.ToInternalAsync`.
pub fn lenovo_battery_commands(
    current: LenovoBatteryMode,
    target: LenovoBatteryMode,
) -> Vec<u32> {
    match target {
        LenovoBatteryMode::Conservation => {
            if current == LenovoBatteryMode::RapidCharge {
                vec![0x8, 0x3]
            } else {
                vec![0x3]
            }
        }
        LenovoBatteryMode::Normal => {
            if current == LenovoBatteryMode::Conservation {
                vec![0x5]
            } else {
                vec![0x8]
            }
        }
        LenovoBatteryMode::RapidCharge => {
            if current == LenovoBatteryMode::Conservation {
                vec![0x5, 0x7]
            } else {
                vec![0x7]
            }
        }
    }
}

/// Builds the binary input packet sent to `\\.\ATKACPI` IOCTL `0x0022240C`:
/// `[method_id: u32 LE][args_len: u32 LE][args bytes...]`.
pub fn build_atk_packet(method_id: u32, args: &[u8]) -> Vec<u8> {
    let mut buf = Vec::with_capacity(8 + args.len());
    buf.extend_from_slice(&method_id.to_le_bytes());
    buf.extend_from_slice(&(args.len() as u32).to_le_bytes());
    buf.extend_from_slice(args);
    buf
}

/// Parses an ASUS `DSTS` response buffer (checks support flag bit 16 = `0x10000`).
pub fn asus_parse_dsts(out_buf: &[u8]) -> Option<u32> {
    if out_buf.len() < 4 {
        return None;
    }
    let val = u32::from_le_bytes([out_buf[0], out_buf[1], out_buf[2], out_buf[3]]);
    if (val & 0x0001_0000) == 0 {
        return None;
    }
    Some(val & 0x0000_FFFF)
}

pub fn validate_asus_battery_limit(limit: u32) -> Result<u32, CoreError> {
    if !(40..=100).contains(&limit) {
        return Err(CoreError::Validation(format!(
            "Giới hạn sạc pin ASUS phải trong khoảng 40%–100% (nhận: {limit}%)"
        )));
    }
    Ok(limit)
}

pub const WINGET_TOOL_WHITELIST: &[(&str, &str, DetectedOem, &str, &str)] = &[
    (
        "BartoszCichecki.LenovoLegionToolkit",
        "Lenovo Legion Toolkit",
        DetectedOem::Lenovo,
        "Thay thế hoàn toàn Lenovo Vantage: RGB bàn phím, Custom Power Mode, MUX Switch, Fan Curve.",
        "https://github.com/BartoszCichecki/LenovoLegionToolkit",
    ),
    (
        "seerge.g-helper",
        "G-Helper",
        DetectedOem::Asus,
        "Thay thế hoàn toàn Armoury Crate: Fan Curve, Undervolt, AniMe Matrix, RGB, GPU Ultimate.",
        "https://github.com/seerge/g-helper",
    ),
    (
        "Rem0o.FanControl",
        "Fan Control",
        DetectedOem::Other,
        "Tùy chỉnh đường cong quạt chi tiết theo cảm biến CPU/GPU cho PC & laptop hỗ trợ.",
        "https://github.com/Rem0o/FanControl.Releases",
    ),
    (
        "emoacht.Monitorian",
        "Monitorian",
        DetectedOem::Other,
        "Điều chỉnh độ sáng nhiều màn hình rời (DDC/CI) nhanh từ khay hệ thống.",
        "https://github.com/emoacht/Monitorian",
    ),
    (
        "xanderfrangos.twinkletray",
        "Twinkle Tray",
        DetectedOem::Other,
        "Thanh trượt độ sáng Windows 11 cho màn hình ngoài, hỗ trợ phím tắt.",
        "https://github.com/xanderfrangos/twinkle-tray",
    ),
];

pub fn is_whitelisted_winget_id(id: &str) -> bool {
    WINGET_TOOL_WHITELIST
        .iter()
        .any(|(wid, _, _, _, _)| wid.eq_ignore_ascii_case(id.trim()))
}

pub fn recommended_oem_tools(detected: DetectedOem) -> Vec<OemToolEntry> {
    let mut list: Vec<OemToolEntry> = WINGET_TOOL_WHITELIST
        .iter()
        .map(|(wid, name, oem, desc, url)| OemToolEntry {
            winget_id: (*wid).to_string(),
            name: (*name).to_string(),
            oem: *oem,
            description: (*desc).to_string(),
            url: (*url).to_string(),
        })
        .collect();
    list.sort_by_key(|t| {
        if t.oem == detected && detected != DetectedOem::Other {
            0
        } else if t.oem == DetectedOem::Other {
            1
        } else {
            2
        }
    });
    list
}

// ---------------------------------------------------------------------------
// Shell / Registry helpers
// ---------------------------------------------------------------------------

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

fn reg_read_sz(key: &str, value_name: &str) -> String {
    let mut cmd = Command::new("reg.exe");
    cmd.args(["query", key, "/v", value_name]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let Ok(out) = cmd.output() else {
        return String::new();
    };
    if !out.status.success() {
        return String::new();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed
            .to_ascii_lowercase()
            .starts_with(&value_name.to_ascii_lowercase())
        {
            if let Some(pos) = trimmed.find("REG_SZ") {
                return trimmed[pos + "REG_SZ".len()..].trim().to_string();
            }
            if let Some(pos) = trimmed.find("REG_MULTI_SZ") {
                return trimmed[pos + "REG_MULTI_SZ".len()..]
                    .trim()
                    .replace(r"\0", " ")
                    .trim()
                    .to_string();
            }
        }
    }
    String::new()
}

pub fn get_system_specs() -> SystemSpecs {
    let manufacturer = reg_read_sz(
        r"HKLM\HARDWARE\DESCRIPTION\System\BIOS",
        "SystemManufacturer",
    );
    let model = reg_read_sz(r"HKLM\HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName");
    let bios_version = reg_read_sz(r"HKLM\HARDWARE\DESCRIPTION\System\BIOS", "BIOSVersion");
    let cpu_name = reg_read_sz(
        r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    );
    let product_name = reg_read_sz(
        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "ProductName",
    );
    let display_version = reg_read_sz(
        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "DisplayVersion",
    );
    let build = reg_read_sz(
        r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
        "CurrentBuildNumber",
    );

    let os_name = if display_version.is_empty() {
        product_name
    } else {
        format!("{product_name} {display_version}")
    };
    let os_name = if build.parse::<u32>().unwrap_or(0) >= 22000 {
        os_name.replace("Windows 10", "Windows 11")
    } else {
        os_name
    };

    let mut gpu_names = Vec::new();
    if let Ok(out) = run_ps(
        "Get-CimInstance Win32_VideoController -ErrorAction SilentlyContinue | Select-Object -ExpandProperty Name",
    ) {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let name = line.trim();
                if !name.is_empty() {
                    gpu_names.push(name.to_string());
                }
            }
        }
    }

    let mut sys = System::new();
    sys.refresh_memory();
    let total_ram_gb = (sys.total_memory() as f64) / (1024.0 * 1024.0 * 1024.0);
    let detected_oem = detect_oem(&manufacturer, &model);

    SystemSpecs {
        manufacturer: if manufacturer.is_empty() {
            "Unknown".to_string()
        } else {
            manufacturer
        },
        model: if model.is_empty() {
            "Unknown".to_string()
        } else {
            model
        },
        bios_version,
        os_name,
        os_build: build,
        cpu_name: if cpu_name.is_empty() {
            "Unknown".to_string()
        } else {
            cpu_name
        },
        gpu_names,
        total_ram_gb,
        detected_oem,
    }
}

// ---------------------------------------------------------------------------
// Universal Display Refresh Rate (Win32)
// ---------------------------------------------------------------------------

#[cfg(windows)]
pub fn get_display_refresh_info() -> Result<DisplayRefreshInfo, CoreError> {
    use std::collections::BTreeSet;
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };

    let mut cur: DEVMODEW = unsafe { std::mem::zeroed() };
    cur.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let ok = unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut cur) };
    if ok == 0 {
        return Err(CoreError::System(
            "Không đọc được cấu hình tần số quét màn hình hiện tại.".to_string(),
        ));
    }

    let width = cur.dmPelsWidth;
    let height = cur.dmPelsHeight;
    let current_hz = cur.dmDisplayFrequency;

    let mut rates = BTreeSet::new();
    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    let mut idx: u32 = 0;
    while unsafe { EnumDisplaySettingsW(std::ptr::null(), idx, &mut mode) } != 0 {
        if mode.dmPelsWidth == width
            && mode.dmPelsHeight == height
            && mode.dmDisplayFrequency >= 30
        {
            rates.insert(mode.dmDisplayFrequency);
        }
        idx = idx.saturating_add(1);
    }
    rates.insert(current_hz);

    Ok(DisplayRefreshInfo {
        width,
        height,
        current_hz,
        supported_hz: rates.into_iter().collect(),
    })
}

#[cfg(not(windows))]
pub fn get_display_refresh_info() -> Result<DisplayRefreshInfo, CoreError> {
    Err(CoreError::System("Windows only".to_string()))
}

#[cfg(windows)]
pub fn set_display_refresh_rate(target_hz: u32) -> Result<DisplayRefreshInfo, CoreError> {
    use windows_sys::Win32::Graphics::Gdi::{
        ChangeDisplaySettingsExW, EnumDisplaySettingsW, CDS_TEST, CDS_UPDATEREGISTRY, DEVMODEW,
        DISP_CHANGE_SUCCESSFUL, DM_DISPLAYFREQUENCY, ENUM_CURRENT_SETTINGS,
    };

    let info = get_display_refresh_info()?;
    if !info.supported_hz.contains(&target_hz) {
        return Err(CoreError::Validation(format!(
            "Tần số quét {target_hz} Hz không được hỗ trợ ở độ phân giải {}×{}.",
            info.width, info.height
        )));
    }

    let mut mode: DEVMODEW = unsafe { std::mem::zeroed() };
    mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
    if unsafe { EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut mode) } == 0 {
        return Err(CoreError::System(
            "Không đọc được DEVMODE hiện tại.".to_string(),
        ));
    }
    mode.dmDisplayFrequency = target_hz;
    mode.dmFields = DM_DISPLAYFREQUENCY;

    let test = unsafe {
        ChangeDisplaySettingsExW(
            std::ptr::null(),
            &mode,
            std::ptr::null_mut(),
            CDS_TEST,
            std::ptr::null(),
        )
    };
    if test != DISP_CHANGE_SUCCESSFUL {
        return Err(CoreError::System(format!(
            "Kiểm tra chuyển sang {target_hz} Hz thất bại (mã {test})."
        )));
    }

    let res = unsafe {
        ChangeDisplaySettingsExW(
            std::ptr::null(),
            &mode,
            std::ptr::null_mut(),
            CDS_UPDATEREGISTRY,
            std::ptr::null(),
        )
    };
    if res != DISP_CHANGE_SUCCESSFUL {
        return Err(CoreError::System(format!(
            "Áp dụng {target_hz} Hz thất bại (mã {res})."
        )));
    }

    get_display_refresh_info()
}

#[cfg(not(windows))]
pub fn set_display_refresh_rate(_target_hz: u32) -> Result<DisplayRefreshInfo, CoreError> {
    Err(CoreError::System("Windows only".to_string()))
}

// ---------------------------------------------------------------------------
// Native DeviceIoControl wrapper (\\.\EnergyDrv & \\.\ATKACPI)
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod win_ioctl {
    use std::ffi::c_void;
    use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, HANDLE, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;

    pub struct DeviceHandle(HANDLE);

    impl DeviceHandle {
        pub fn open(device_path: &str) -> Result<Self, u32> {
            let wide: Vec<u16> = device_path.encode_utf16().chain(std::iter::once(0)).collect();
            let h = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    GENERIC_READ | GENERIC_WRITE,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    std::ptr::null_mut(),
                )
            };
            if h == INVALID_HANDLE_VALUE || h.is_null() {
                Err(unsafe { GetLastError() })
            } else {
                Ok(Self(h))
            }
        }

        pub fn ioctl(&self, code: u32, input: &[u8], output: &mut [u8]) -> Result<u32, u32> {
            let mut returned: u32 = 0;
            let ok = unsafe {
                DeviceIoControl(
                    self.0,
                    code,
                    input.as_ptr() as *const c_void,
                    input.len() as u32,
                    output.as_mut_ptr() as *mut c_void,
                    output.len() as u32,
                    &mut returned,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                Err(unsafe { GetLastError() })
            } else {
                Ok(returned)
            }
        }
    }

    impl Drop for DeviceHandle {
        fn drop(&mut self) {
            unsafe {
                CloseHandle(self.0);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// Lenovo Legion / LOQ native controller
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn lenovo_energy_ioctl(value: u32) -> Result<u32, CoreError> {
    let dev = win_ioctl::DeviceHandle::open(r"\\.\EnergyDrv").map_err(|code| {
        CoreError::System(format!(
            "Không mở được driver Lenovo EnergyDrv (mã {code}). Máy cần driver Lenovo Energy Management."
        ))
    })?;
    let mut out = [0u8; 4];
    dev.ioctl(
        LENOVO_IOCTL_BATTERY_CHARGE_MODE,
        &value.to_le_bytes(),
        &mut out,
    )
    .map_err(|code| CoreError::System(format!("Lenovo EnergyDrv IOCTL thất bại (mã {code}).")))?;
    Ok(u32::from_le_bytes(out))
}

#[cfg(not(windows))]
fn lenovo_energy_ioctl(_value: u32) -> Result<u32, CoreError> {
    Err(CoreError::System("Windows only".to_string()))
}

fn lenovo_wmi_get(method: &str) -> Option<u32> {
    let script = format!(
        "(Get-CimInstance -Namespace root/WMI -ClassName LENOVO_GAMEZONE_DATA -ErrorAction Stop | \
         Invoke-CimMethod -MethodName {method} -ErrorAction Stop).Data"
    );
    let out = run_ps(&script).ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8_lossy(&out.stdout).trim().parse::<u32>().ok()
}

fn lenovo_wmi_set(method: &str, data: u32) -> Result<(), CoreError> {
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_GAMEZONE_DATA -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName {method} -Arguments @{{Data={data}}} -ErrorAction Stop | Out-Null"
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!(
            "LENOVO_GAMEZONE_DATA.{method}({data}) thất bại: {err}"
        )));
    }
    Ok(())
}

pub fn get_lenovo_status(detected: DetectedOem) -> LenovoStatus {
    if detected != DetectedOem::Lenovo {
        return LenovoStatus {
            battery_supported: false,
            battery_mode: None,
            gamezone_supported: false,
            thermal_mode: None,
            overdrive_supported: false,
            overdrive_enabled: None,
            message: Some("Thiết bị không phải Lenovo Legion/LOQ.".to_string()),
        };
    }

    let (battery_supported, battery_mode) = match lenovo_energy_ioctl(0xFF)
        .and_then(lenovo_parse_battery_state)
    {
        Ok(mode) => (true, Some(mode)),
        Err(_) => (false, None),
    };

    let thermal_mode = lenovo_wmi_get("GetSmartFanMode").and_then(LenovoThermalMode::from_wmi_code);
    let gamezone_supported = thermal_mode.is_some();

    let od_raw = lenovo_wmi_get("GetODStatus");
    let overdrive_supported = od_raw.is_some();
    let overdrive_enabled = od_raw.map(|v| v != 0);

    let message = if !battery_supported && !gamezone_supported {
        Some("Không tìm thấy EnergyDrv hoặc LENOVO_GAMEZONE_DATA (cần chạy bằng quyền Admin & cài driver Lenovo).".to_string())
    } else {
        None
    };

    LenovoStatus {
        battery_supported,
        battery_mode,
        gamezone_supported,
        thermal_mode,
        overdrive_supported,
        overdrive_enabled,
        message,
    }
}

pub fn lenovo_set_battery_mode(target: LenovoBatteryMode) -> Result<LenovoBatteryMode, CoreError> {
    let raw = lenovo_energy_ioctl(0xFF)?;
    let current = lenovo_parse_battery_state(raw)?;
    for cmd in lenovo_battery_commands(current, target) {
        let _ = lenovo_energy_ioctl(cmd)?;
    }
    Ok(target)
}

pub fn lenovo_set_thermal_mode(mode: LenovoThermalMode) -> Result<LenovoThermalMode, CoreError> {
    lenovo_wmi_set("SetSmartFanMode", mode.to_wmi_code())?;
    Ok(mode)
}

pub fn lenovo_set_overdrive(enabled: bool) -> Result<bool, CoreError> {
    lenovo_wmi_set("SetODStatus", if enabled { 1 } else { 0 })?;
    Ok(enabled)
}

// ---------------------------------------------------------------------------
// ASUS ROG / TUF native controller (G-Helper ATKACPI protocol)
// ---------------------------------------------------------------------------

#[cfg(windows)]
fn asus_dsts(device_id: u32) -> Result<Option<u32>, CoreError> {
    let dev = win_ioctl::DeviceHandle::open(r"\\.\ATKACPI").map_err(|code| {
        CoreError::System(format!(
            "Không mở được \\\\.\\ATKACPI (mã {code}). Cần ASUS System Control Interface v3."
        ))
    })?;
    let packet = build_atk_packet(ASUS_METHOD_DSTS, &device_id.to_le_bytes());
    let mut out = [0u8; 16];
    dev.ioctl(ASUS_IOCTL_ATKACPI, &packet, &mut out)
        .map_err(|code| CoreError::System(format!("ATKACPI DSTS thất bại (mã {code}).")))?;
    Ok(asus_parse_dsts(&out))
}

#[cfg(windows)]
fn asus_devs(device_id: u32, status: u32) -> Result<i32, CoreError> {
    let dev = win_ioctl::DeviceHandle::open(r"\\.\ATKACPI").map_err(|code| {
        CoreError::System(format!(
            "Không mở được \\\\.\\ATKACPI (mã {code}). Cần ASUS System Control Interface v3."
        ))
    })?;
    let mut args = [0u8; 8];
    args[0..4].copy_from_slice(&device_id.to_le_bytes());
    args[4..8].copy_from_slice(&status.to_le_bytes());
    let packet = build_atk_packet(ASUS_METHOD_DEVS, &args);
    let mut out = [0u8; 16];
    dev.ioctl(ASUS_IOCTL_ATKACPI, &packet, &mut out)
        .map_err(|code| CoreError::System(format!("ATKACPI DEVS thất bại (mã {code}).")))?;
    Ok(i32::from_le_bytes([out[0], out[1], out[2], out[3]]))
}

#[cfg(not(windows))]
fn asus_dsts(_device_id: u32) -> Result<Option<u32>, CoreError> {
    Err(CoreError::System("Windows only".to_string()))
}

#[cfg(not(windows))]
fn asus_devs(_device_id: u32, _status: u32) -> Result<i32, CoreError> {
    Err(CoreError::System("Windows only".to_string()))
}

pub fn get_asus_status(detected: DetectedOem) -> AsusStatus {
    if detected != DetectedOem::Asus {
        return AsusStatus {
            acpi_supported: false,
            battery_limit_supported: false,
            battery_limit_pct: None,
            performance_supported: false,
            performance_mode: None,
            gpu_eco_supported: false,
            gpu_eco_enabled: None,
            overdrive_supported: false,
            overdrive_enabled: None,
            message: Some("Thiết bị không phải ASUS ROG/TUF.".to_string()),
        };
    }

    let perf_val = asus_dsts(ASUS_DEVID_PERF_MODE);
    if perf_val.is_err() {
        return AsusStatus {
            acpi_supported: false,
            battery_limit_supported: false,
            battery_limit_pct: None,
            performance_supported: false,
            performance_mode: None,
            gpu_eco_supported: false,
            gpu_eco_enabled: None,
            overdrive_supported: false,
            overdrive_enabled: None,
            message: Some("Không mở được \\\\.\\ATKACPI (cần cài ASUS System Control Interface v3 & chạy quyền Admin).".to_string()),
        };
    }

    let perf_mode = perf_val
        .ok()
        .flatten()
        .or_else(|| asus_dsts(ASUS_DEVID_VIVOBOOK_MODE).ok().flatten())
        .and_then(AsusPerformanceMode::from_acpi_code);

    let eco = asus_dsts(ASUS_DEVID_GPU_ECO_ROG).ok().flatten();
    let od = asus_dsts(ASUS_DEVID_SCREEN_OVERDRIVE).ok().flatten();
    let bat = asus_dsts(ASUS_DEVID_BATTERY_LIMIT).ok().flatten();

    AsusStatus {
        acpi_supported: true,
        battery_limit_supported: true,
        battery_limit_pct: bat.filter(|v| (40..=100).contains(v)),
        performance_supported: perf_mode.is_some(),
        performance_mode: perf_mode,
        gpu_eco_supported: eco.is_some(),
        gpu_eco_enabled: eco.map(|v| v != 0),
        overdrive_supported: od.is_some(),
        overdrive_enabled: od.map(|v| v != 0),
        message: None,
    }
}

pub fn asus_set_battery_limit(limit: u32) -> Result<u32, CoreError> {
    let valid = validate_asus_battery_limit(limit)?;
    let res = asus_devs(ASUS_DEVID_BATTERY_LIMIT, valid)?;
    if res != 1 {
        return Err(CoreError::System(format!(
            "ASUS firmware từ chối đặt giới hạn sạc {valid}% (code={res})."
        )));
    }
    Ok(valid)
}

pub fn asus_set_performance_mode(mode: AsusPerformanceMode) -> Result<AsusPerformanceMode, CoreError> {
    let code = mode.to_acpi_code();
    let primary = asus_devs(ASUS_DEVID_PERF_MODE, code);
    if matches!(primary, Ok(1)) {
        return Ok(mode);
    }
    let fallback = asus_devs(ASUS_DEVID_VIVOBOOK_MODE, code)?;
    if fallback != 1 {
        return Err(CoreError::System(format!(
            "ASUS firmware từ chối chuyển chế độ hiệu năng (code={fallback})."
        )));
    }
    Ok(mode)
}

pub fn asus_set_gpu_eco(enabled: bool) -> Result<bool, CoreError> {
    let res = asus_devs(ASUS_DEVID_GPU_ECO_ROG, if enabled { 1 } else { 0 })?;
    if res != 1 {
        return Err(CoreError::System(format!(
            "ASUS firmware từ chối chuyển GPU Eco Mode (code={res})."
        )));
    }
    Ok(enabled)
}

pub fn asus_set_overdrive(enabled: bool) -> Result<bool, CoreError> {
    let res = asus_devs(ASUS_DEVID_SCREEN_OVERDRIVE, if enabled { 1 } else { 0 })?;
    if res != 1 {
        return Err(CoreError::System(format!(
            "ASUS firmware từ chối chuyển Panel Overdrive (code={res})."
        )));
    }
    Ok(enabled)
}

pub fn get_oem_hardware_status() -> OemHardwareStatus {
    let specs = get_system_specs();
    let display = get_display_refresh_info().ok();
    let lenovo = get_lenovo_status(specs.detected_oem);
    let asus = get_asus_status(specs.detected_oem);
    let recommended_tools = recommended_oem_tools(specs.detected_oem);

    OemHardwareStatus {
        specs,
        display,
        lenovo,
        asus,
        recommended_tools,
    }
}

pub fn install_oem_tool_winget(winget_id: &str) -> Result<String, CoreError> {
    let trimmed = winget_id.trim();
    if !is_whitelisted_winget_id(trimmed) {
        return Err(CoreError::ProtectedTarget(format!(
            "Gói `{trimmed}` không nằm trong danh sách OEM Hub được phép cài đặt."
        )));
    }
    let mut cmd = Command::new("winget");
    cmd.args([
        "install",
        "--id",
        trimmed,
        "--exact",
        "--accept-package-agreements",
        "--accept-source-agreements",
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output()?;
    if !out.status.success() {
        let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };
        return Err(CoreError::System(format!(
            "Cài đặt `{trimmed}` qua winget thất bại: {detail}"
        )));
    }
    Ok(format!("Đã cài đặt thành công {trimmed} qua winget."))
}
