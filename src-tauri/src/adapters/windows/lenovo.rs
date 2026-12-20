//! Full native Lenovo Legion / LOQ controller modeled on `LenovoLegionToolkit`.
//!
//! Uses official Lenovo drivers (`\\.\EnergyDrv`) + WMI (`LENOVO_GAMEZONE_DATA`,
//! `LENOVO_OTHER_METHOD`, `LENOVO_CAPABILITY_DATA_00/01`, `LENOVO_DISCRETE_DATA`,
//! `LENOVO_FAN_METHOD`, `LENOVO_FAN_TABLE_DATA`, `LENOVO_CPU_METHOD`,
//! `LENOVO_GPU_METHOD`, `LENOVO_LIGHTING_DATA/METHOD`) + UEFI variable fallback
//! + Core Audio COM (microphone mute) + `nvapi64.dll` (optional GPU OC offset
//! with immediate zero-reset safety). No `WinRing0` or raw EC access.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::Command;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::adapters::windows::hardware::{
    self as win_hw, DetectedOem, DisplayRefreshInfo, LenovoBatteryMode,
};
use crate::adapters::windows::memory::is_protected_process;
use crate::core::models::CoreError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

// ---------------------------------------------------------------------------
// Verified Lenovo EnergyDrv IOCTL codes
// ---------------------------------------------------------------------------

pub const IOCTL_ENERGY_SETTINGS: u32 = 0x8310_20E8;
pub const IOCTL_ENERGY_BATTERY_CHARGE_MODE: u32 = 0x8310_20F8;
pub const IOCTL_ENERGY_BATTERY_NIGHT_CHARGE: u32 = 0x8310_2150;
pub const IOCTL_ENERGY_KEYBOARD: u32 = 0x8310_2144;

// ---------------------------------------------------------------------------
// Verified Lenovo CapabilityID constants (from LLT Enums.cs)
// ---------------------------------------------------------------------------

pub const CAP_IGPU_MODE: u32 = 0x0001_0000;
pub const CAP_FLIP_TO_START: u32 = 0x0003_0000;
pub const CAP_IGPU_MODE_CHANGE_STATUS: u32 = 0x000F_0000;

pub const CAP_CPU_SHORT_TERM_POWER_LIMIT: u32 = 0x0101_FF00;
pub const CAP_CPU_LONG_TERM_POWER_LIMIT: u32 = 0x0102_FF00;
pub const CAP_CPU_PEAK_POWER_LIMIT: u32 = 0x0103_FF00;
pub const CAP_CPU_TEMPERATURE_LIMIT: u32 = 0x0104_FF00;
pub const CAP_APU_SPPT_POWER_LIMIT: u32 = 0x0105_FF00;
pub const CAP_CPU_CROSS_LOADING_POWER_LIMIT: u32 = 0x0106_FF00;
pub const CAP_CPU_PL1_TAU: u32 = 0x0107_FF00;

pub const CAP_GPU_POWER_BOOST: u32 = 0x0201_FF00;
pub const CAP_GPU_CONFIGURABLE_TGP: u32 = 0x0202_FF00;
pub const CAP_GPU_TEMPERATURE_LIMIT: u32 = 0x0203_FF00;
pub const CAP_GPU_TOTAL_POWER_AC_OFFSET: u32 = 0x0204_FF00;
pub const CAP_GPU_TO_CPU_DYNAMIC_BOOST: u32 = 0x020B_FF00;

pub const CAP_INSTANT_BOOT_AC: u32 = 0x0301_0001;
pub const CAP_INSTANT_BOOT_USB_PD: u32 = 0x0301_0002;
pub const CAP_FAN_FULL_SPEED: u32 = 0x0402_0000;

pub const FAN_TABLE_MIN_V1: [u16; 10] = [0, 0, 0, 0, 0, 0, 0, 1, 3, 5];
pub const FAN_TABLE_MIN_V2: [u16; 10] = [1, 1, 1, 1, 1, 1, 1, 1, 3, 5];
pub const FAN_TABLE_DEFAULT: [u16; 10] = [1, 2, 3, 4, 5, 6, 7, 8, 9, 10];

// ---------------------------------------------------------------------------
// Domain enums & DTOs
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LenovoPowerMode {
    Quiet,
    Balanced,
    Performance,
    Custom,
}

impl LenovoPowerMode {
    pub fn to_wmi_code(self) -> u32 {
        match self {
            LenovoPowerMode::Quiet => 1,
            LenovoPowerMode::Balanced => 2,
            LenovoPowerMode::Performance => 3,
            LenovoPowerMode::Custom => 255,
        }
    }

    pub fn from_wmi_code(code: u32) -> Option<Self> {
        match code {
            1 => Some(LenovoPowerMode::Quiet),
            2 => Some(LenovoPowerMode::Balanced),
            3 => Some(LenovoPowerMode::Performance),
            254 | 255 => Some(LenovoPowerMode::Custom),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlwaysOnUsbMode {
    Off,
    OnWhenSleeping,
    OnAlways,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InstantBootMode {
    Off,
    AcAdapter,
    UsbPowerDelivery,
    AcAdapterAndUsbPowerDelivery,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum HybridMode {
    Hybrid,
    HybridIgpuOnly,
    HybridAuto,
    DgpuOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WhiteKeyboardBacklightMode {
    Off,
    Low,
    High,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DgpuStatusDto {
    pub available: bool,
    pub state: String,
    pub pstate: Option<String>,
    pub name: Option<String>,
    pub device_id: Option<String>,
    pub temperature_c: Option<i32>,
    pub power_w: Option<String>,
    pub active_apps: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GpuOcStatusDto {
    pub supported: bool,
    pub enabled: bool,
    pub core_delta_mhz: i32,
    pub memory_delta_mhz: i32,
    pub max_core_delta_mhz: i32,
    pub max_memory_delta_mhz: i32,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LenovoFullStatus {
    pub is_lenovo: bool,
    pub model_name: String,
    pub manufacturer: String,
    pub power_mode_supported: bool,
    pub power_mode: Option<LenovoPowerMode>,
    pub custom_mode_supported: bool,
    pub battery_mode_supported: bool,
    pub battery_mode: Option<LenovoBatteryMode>,
    pub battery_night_charge_supported: bool,
    pub battery_night_charge: Option<bool>,
    pub always_on_usb_supported: bool,
    pub always_on_usb: Option<AlwaysOnUsbMode>,
    pub instant_boot_supported: bool,
    pub instant_boot: Option<InstantBootMode>,
    pub flip_to_boot_supported: bool,
    pub flip_to_boot: Option<bool>,
    pub overdrive_supported: bool,
    pub overdrive_enabled: Option<bool>,
    pub display: Option<DisplayRefreshInfo>,
    pub hybrid_mode_supported: bool,
    pub hybrid_mode: Option<HybridMode>,
    pub dgpu_supported_modes: Vec<HybridMode>,
    pub dgpu: DgpuStatusDto,
    pub gpu_oc: GpuOcStatusDto,
    pub mic_supported: bool,
    pub mic_muted: Option<bool>,
    pub keyboard_backlight_supported: bool,
    pub keyboard_backlight: Option<WhiteKeyboardBacklightMode>,
    pub panel_logo_supported: bool,
    pub panel_logo_enabled: Option<bool>,
    pub touchpad_lock_supported: bool,
    pub touchpad_locked: Option<bool>,
    pub fn_lock_supported: bool,
    pub fn_locked: Option<bool>,
    pub win_key_lock_supported: bool,
    pub win_key_locked: Option<bool>,
    pub vantage_running: bool,
    pub legion_zone_running: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StepperValueDto {
    pub id: String,
    pub value: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub default_value: Option<i32>,
    pub steps: Vec<i32>,
    pub unit: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FanTableDataDto {
    pub fan_id: u8,
    pub sensor_id: u8,
    pub label: String,
    pub temps: Vec<u16>,
    pub speeds: Vec<u16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LenovoCustomPresetDto {
    pub id: String,
    pub name: String,
    pub values: BTreeMap<String, i32>,
    pub fan_levels: Vec<u16>,
    pub fan_full_speed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LenovoModeDefaultsDto {
    pub mode: String,
    pub values: BTreeMap<String, i32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LenovoCustomModeState {
    pub supported: bool,
    pub is_v2: bool,
    pub active_preset_id: String,
    pub presets: Vec<LenovoCustomPresetDto>,
    pub capabilities: Vec<StepperValueDto>,
    pub fan_min_levels: Vec<u16>,
    pub fan_default_levels: Vec<u16>,
    pub fan_temps: Vec<u16>,
    pub fan_tables: Vec<FanTableDataDto>,
    pub fan_full_speed: bool,
    pub mode_defaults: Vec<LenovoModeDefaultsDto>,
    pub vantage_running: bool,
    pub legion_zone_running: bool,
    pub message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LenovoCustomModeSavePayload {
    pub active_preset_id: String,
    pub presets: Vec<LenovoCustomPresetDto>,
}

// ---------------------------------------------------------------------------
// Pure protocol parsers / encoders (100% unit-testable without OEM hardware)
// ---------------------------------------------------------------------------

/// `IOCTL_ENERGY_SETTINGS` (`0x831020E8`, in=`0x2`): byte-swap, bit 31 = on, bit 23 = OnAlways.
pub fn parse_always_on_usb(raw: u32) -> AlwaysOnUsbMode {
    let s = raw.swap_bytes();
    if ((s >> 31) & 1) != 0 {
        if ((s >> 23) & 1) != 0 {
            AlwaysOnUsbMode::OnAlways
        } else {
            AlwaysOnUsbMode::OnWhenSleeping
        }
    } else {
        AlwaysOnUsbMode::Off
    }
}

pub fn always_on_usb_commands(mode: AlwaysOnUsbMode) -> &'static [u32] {
    match mode {
        AlwaysOnUsbMode::Off => &[0xB, 0x12],
        AlwaysOnUsbMode::OnWhenSleeping => &[0xA, 0x12],
        AlwaysOnUsbMode::OnAlways => &[0xA, 0x13],
    }
}

/// `IOCTL_ENERGY_SETTINGS` (`0x831020E8`, in=`0x2`): NO byte-swap, bit 10 = FnLock On.
pub fn parse_fn_lock(raw: u32) -> bool {
    ((raw >> 10) & 1) != 0
}

pub fn fn_lock_command(enabled: bool) -> u32 {
    if enabled {
        0xE
    } else {
        0xF
    }
}

/// `IOCTL_ENERGY_BATTERY_NIGHT_CHARGE` (`0x83102150`, in=`0x11`): bit 0 = valid, bit 4 = on.
pub fn parse_battery_night_charge(raw: u32) -> Result<bool, CoreError> {
    if (raw & 1) != 0 {
        Ok(((raw >> 4) & 1) != 0)
    } else {
        Err(CoreError::System(format!(
            "Trạng thái sạc pin qua đêm không xác định (raw=0x{raw:08X})"
        )))
    }
}

pub fn battery_night_charge_command(enabled: bool) -> u32 {
    if enabled {
        0x8000_0012
    } else {
        0x0000_0012
    }
}

/// `IOCTL_ENERGY_KEYBOARD` (`0x83102144`, in=`0x1`): `(raw >> 1) == 0x2`.
pub fn is_white_kbd_driver_supported(raw: u32) -> bool {
    (raw >> 1) == 0x2
}

/// `IOCTL_ENERGY_KEYBOARD` (`0x83102144`, in=`0x22`): `0x1 => Off`, `0x3 => Low`, `0x5 => High`.
pub fn parse_white_kbd_backlight(raw: u32) -> Result<WhiteKeyboardBacklightMode, CoreError> {
    match raw {
        0x1 => Ok(WhiteKeyboardBacklightMode::Off),
        0x3 => Ok(WhiteKeyboardBacklightMode::Low),
        0x5 => Ok(WhiteKeyboardBacklightMode::High),
        _ => Err(CoreError::System(format!(
            "Trạng thái đèn bàn phím Lenovo không xác định (raw=0x{raw:08X})"
        ))),
    }
}

pub fn white_kbd_backlight_command(mode: WhiteKeyboardBacklightMode) -> u32 {
    match mode {
        WhiteKeyboardBacklightMode::Off => 0x0_0023,
        WhiteKeyboardBacklightMode::Low => 0x1_0023,
        WhiteKeyboardBacklightMode::High => 0x2_0023,
    }
}

pub fn pack_hybrid_mode(gsync_on: bool, igpu_mode: u32) -> HybridMode {
    if gsync_on {
        HybridMode::DgpuOnly
    } else {
        match igpu_mode {
            1 => HybridMode::HybridIgpuOnly,
            2 => HybridMode::HybridAuto,
            _ => HybridMode::Hybrid,
        }
    }
}

pub fn unpack_hybrid_mode(mode: HybridMode) -> (u32, u32) {
    match mode {
        HybridMode::Hybrid => (0, 0),
        HybridMode::HybridIgpuOnly => (0, 1),
        HybridMode::HybridAuto => (0, 2),
        HybridMode::DgpuOnly => (1, 0),
    }
}

pub fn pack_instant_boot(ac: bool, usb_pd: bool) -> InstantBootMode {
    match (ac, usb_pd) {
        (true, true) => InstantBootMode::AcAdapterAndUsbPowerDelivery,
        (true, false) => InstantBootMode::AcAdapter,
        (false, true) => InstantBootMode::UsbPowerDelivery,
        (false, false) => InstantBootMode::Off,
    }
}

pub fn unpack_instant_boot(mode: InstantBootMode) -> (bool, bool) {
    match mode {
        InstantBootMode::Off => (false, false),
        InstantBootMode::AcAdapter => (true, false),
        InstantBootMode::UsbPowerDelivery => (false, true),
        InstantBootMode::AcAdapterAndUsbPowerDelivery => (true, true),
    }
}

/// Encodes a 10-point Lenovo `FanTable` into the exact 64-byte WMI buffer (`FSTM`/`FSID`/`FSTL`/`FSS0..FSS9`).
pub fn encode_fan_table_bytes(levels: &[u16; 10]) -> [u8; 64] {
    let mut buf = [0u8; 64];
    buf[0] = 1; // FSTM = 1
    buf[1] = 0; // FSID = 0
    // buf[2..6] = FSTL = 0u32 LE (already zero)
    for (i, &lvl) in levels.iter().enumerate() {
        let off = 6 + i * 2;
        let bytes = lvl.to_le_bytes();
        buf[off] = bytes[0];
        buf[off + 1] = bytes[1];
    }
    buf
}

pub fn validate_fan_table(levels: &[u16; 10], is_v2: bool) -> Result<(), CoreError> {
    let mins = if is_v2 {
        &FAN_TABLE_MIN_V2
    } else {
        &FAN_TABLE_MIN_V1
    };
    for i in 0..10 {
        if levels[i] < mins[i] || levels[i] > 10 {
            return Err(CoreError::Validation(format!(
                "Mốc quạt #{} = {} không hợp lệ (phạm vi cho phép: {}..=10).",
                i + 1,
                levels[i],
                mins[i]
            )));
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// NVAPI P-States 2.0 struct layout (exact 7316 bytes on Win64)
// ---------------------------------------------------------------------------

pub const NVAPI_MAX_GPU_PSTATE20_PSTATES: usize = 16;
pub const NVAPI_MAX_GPU_PSTATE20_CLOCKS: usize = 8;
pub const NVAPI_MAX_GPU_PSTATE20_BASE_VOLTAGES: usize = 4;

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct NvParamDelta {
    pub value: i32,
    pub min: i32,
    pub max: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct NvClockEntryV1 {
    pub domain_id: u32,
    pub type_id: u32,
    pub bitfield: u32,
    pub freq_delta_khz: NvParamDelta,
    pub data: [u32; 5],
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
pub struct NvBaseVoltageEntryV1 {
    pub domain_id: u32,
    pub bitfield: u32,
    pub volt_uv: u32,
    pub volt_delta_uv: NvParamDelta,
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct NvPstateSubEntry {
    pub pstate_id: u32,
    pub bitfield: u32,
    pub clocks: [NvClockEntryV1; NVAPI_MAX_GPU_PSTATE20_CLOCKS],
    pub base_voltages: [NvBaseVoltageEntryV1; NVAPI_MAX_GPU_PSTATE20_BASE_VOLTAGES],
}

impl Default for NvPstateSubEntry {
    fn default() -> Self {
        Self {
            pstate_id: 0,
            bitfield: 0,
            clocks: [NvClockEntryV1::default(); NVAPI_MAX_GPU_PSTATE20_CLOCKS],
            base_voltages: [NvBaseVoltageEntryV1::default(); NVAPI_MAX_GPU_PSTATE20_BASE_VOLTAGES],
        }
    }
}

#[repr(C)]
#[derive(Copy, Clone)]
pub struct NvGpuPerfPstates20InfoV1 {
    pub version: u32,
    pub bitfield: u32,
    pub num_pstates: u32,
    pub num_clocks: u32,
    pub num_base_voltages: u32,
    pub pstates: [NvPstateSubEntry; NVAPI_MAX_GPU_PSTATE20_PSTATES],
}

impl Default for NvGpuPerfPstates20InfoV1 {
    fn default() -> Self {
        let size = std::mem::size_of::<Self>() as u32;
        Self {
            version: size | (1 << 16),
            bitfield: 0,
            num_pstates: 0,
            num_clocks: 0,
            num_base_voltages: 0,
            pstates: [NvPstateSubEntry::default(); NVAPI_MAX_GPU_PSTATE20_PSTATES],
        }
    }
}

pub const fn nvapi_pstates20_struct_size() -> usize {
    std::mem::size_of::<NvGpuPerfPstates20InfoV1>()
}

// ---------------------------------------------------------------------------
// Local JSON persistence for Custom Mode presets & GPU OC state
// ---------------------------------------------------------------------------

fn wintune_data_dir() -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("WinTuneStudio")
}

fn custom_presets_path() -> PathBuf {
    wintune_data_dir().join("lenovo_custom_presets.json")
}

fn gpu_oc_path() -> PathBuf {
    wintune_data_dir().join("lenovo_gpu_oc.json")
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct StoredGpuOc {
    enabled: bool,
    core_delta_mhz: i32,
    memory_delta_mhz: i32,
}

fn load_stored_gpu_oc() -> StoredGpuOc {
    std::fs::read_to_string(gpu_oc_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_stored_gpu_oc(st: &StoredGpuOc) {
    let path = gpu_oc_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(st) {
        let _ = std::fs::write(path, json);
    }
}

fn load_stored_presets() -> Option<LenovoCustomModeSavePayload> {
    std::fs::read_to_string(custom_presets_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

fn save_stored_presets(payload: &LenovoCustomModeSavePayload) -> Result<(), CoreError> {
    let path = custom_presets_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let json = serde_json::to_string_pretty(payload)
        .map_err(|e| CoreError::System(format!("Lưu preset thất bại: {e}")))?;
    std::fs::write(path, json)
        .map_err(|e| CoreError::System(format!("Ghi file preset thất bại: {e}")))?;
    Ok(())
}

// ---------------------------------------------------------------------------
// PowerShell helper (hidden window)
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

fn run_exe(program: &str, args: &[&str]) -> Result<std::process::Output, CoreError> {
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    Ok(cmd.output()?)
}

// ---------------------------------------------------------------------------
// Native Windows IOCTL, UEFI, Display Power, COM Mic, NVAPI helpers
// ---------------------------------------------------------------------------

#[cfg(windows)]
mod native {
    use std::ffi::c_void;

    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, BOOL, HANDLE, HWND, INVALID_HANDLE_VALUE, LPARAM, LUID, WPARAM,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, FILE_ATTRIBUTE_NORMAL, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    const GENERIC_READ: u32 = 0x8000_0000;
    const GENERIC_WRITE: u32 = 0x4000_0000;
    const FILE_READ_DATA: u32 = 0x0001;
    const FILE_WRITE_DATA: u32 = 0x0002;

    const TOKEN_ADJUST_PRIVILEGES: u32 = 0x0020;
    const TOKEN_QUERY: u32 = 0x0008;
    const SE_PRIVILEGE_ENABLED: u32 = 0x0002;

    const WM_SYSCOMMAND: u32 = 0x0112;
    const SC_MONITORPOWER: WPARAM = 0xF170;
    const SMTO_ABORTIFHUNG: u32 = 0x0002;
    const HWND_BROADCAST: HWND = 0xFFFFisize as HWND;

    const COINIT_MULTITHREADED: u32 = 0x0;
    const CLSCTX_ALL: u32 = 23;
    const E_CAPTURE: u32 = 1;
    const DEVICE_STATE_ACTIVE: u32 = 1;

    #[repr(C)]
    #[derive(Copy, Clone)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    const CLSID_MM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xBCDE_0395,
        data2: 0xE52F,
        data3: 0x467C,
        data4: [0x8E, 0x3D, 0xC4, 0x57, 0x92, 0x91, 0x69, 0x2E],
    };
    const IID_IMM_DEVICE_ENUMERATOR: Guid = Guid {
        data1: 0xA956_64D2,
        data2: 0x9614,
        data3: 0x4F35,
        data4: [0xA7, 0x46, 0xDE, 0x8D, 0xB6, 0x36, 0x17, 0xE6],
    };
    const IID_IAUDIO_ENDPOINT_VOLUME: Guid = Guid {
        data1: 0x5CDF_2C82,
        data2: 0x841E,
        data3: 0x4546,
        data4: [0x97, 0x22, 0x0C, 0xF7, 0x40, 0x78, 0x22, 0x9A],
    };

    #[repr(C)]
    struct LuidAndAttributes {
        luid: LUID,
        attributes: u32,
    }

    #[repr(C)]
    struct TokenPrivileges {
        privilege_count: u32,
        privileges: [LuidAndAttributes; 1],
    }

    #[link(name = "user32")]
    extern "system" {
        fn SendMessageTimeoutW(
            hwnd: HWND,
            msg: u32,
            wparam: WPARAM,
            lparam: LPARAM,
            flags: u32,
            timeout: u32,
            result: *mut usize,
        ) -> isize;
    }

    #[link(name = "advapi32")]
    extern "system" {
        fn OpenProcessToken(process_handle: HANDLE, desired_access: u32, token: *mut HANDLE) -> BOOL;
        fn LookupPrivilegeValueW(system_name: *const u16, name: *const u16, luid: *mut LUID) -> BOOL;
        fn AdjustTokenPrivileges(
            token: HANDLE,
            disable_all: BOOL,
            new_state: *const TokenPrivileges,
            buf_len: u32,
            prev_state: *mut TokenPrivileges,
            ret_len: *mut u32,
        ) -> BOOL;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> HANDLE;
        fn GetFirmwareEnvironmentVariableW(
            name: *const u16,
            guid: *const u16,
            buf: *mut c_void,
            size: u32,
        ) -> u32;
        fn SetFirmwareEnvironmentVariableExW(
            name: *const u16,
            guid: *const u16,
            buf: *const c_void,
            size: u32,
            attributes: u32,
        ) -> BOOL;
        fn LoadLibraryA(name: *const u8) -> *mut c_void;
        fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
    }

    #[link(name = "ole32")]
    extern "system" {
        fn CoInitializeEx(reserved: *mut c_void, co_init: u32) -> i32;
        fn CoUninitialize();
        fn CoCreateInstance(
            clsid: *const Guid,
            outer: *mut c_void,
            cls_ctx: u32,
            iid: *const Guid,
            out: *mut *mut c_void,
        ) -> i32;
    }

    pub fn energy_ioctl(code: u32, value: u32) -> Result<u32, u32> {
        let wide: Vec<u16> = r"\\.\EnergyDrv".encode_utf16().chain(std::iter::once(0)).collect();
        let mut h = unsafe {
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
            h = unsafe {
                CreateFileW(
                    wide.as_ptr(),
                    FILE_READ_DATA | FILE_WRITE_DATA,
                    FILE_SHARE_READ | FILE_SHARE_WRITE,
                    std::ptr::null(),
                    OPEN_EXISTING,
                    FILE_ATTRIBUTE_NORMAL,
                    std::ptr::null_mut(),
                )
            };
        }
        if h == INVALID_HANDLE_VALUE || h.is_null() {
            return Err(unsafe { GetLastError() });
        }
        let mut out = [0u8; 4];
        let mut returned: u32 = 0;
        let ok = unsafe {
            DeviceIoControl(
                h,
                code,
                value.to_le_bytes().as_ptr() as *const c_void,
                4,
                out.as_mut_ptr() as *mut c_void,
                4,
                &mut returned,
                std::ptr::null_mut(),
            )
        };
        let err = unsafe { GetLastError() };
        unsafe { CloseHandle(h) };
        if ok == 0 {
            Err(err)
        } else {
            Ok(u32::from_le_bytes(out))
        }
    }

    fn enable_system_env_privilege() -> bool {
        let mut token: HANDLE = std::ptr::null_mut();
        let ok = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut token) };
        if ok == 0 || token.is_null() {
            return false;
        }
        let priv_name: Vec<u16> = "SeSystemEnvironmentPrivilege"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut luid = LUID { LowPart: 0, HighPart: 0 };
        let ok_luid = unsafe { LookupPrivilegeValueW(std::ptr::null(), priv_name.as_ptr(), &mut luid) };
        if ok_luid == 0 {
            unsafe { CloseHandle(token) };
            return false;
        }
        let tp = TokenPrivileges {
            privilege_count: 1,
            privileges: [LuidAndAttributes {
                luid,
                attributes: SE_PRIVILEGE_ENABLED,
            }],
        };
        let ok_adj = unsafe {
            AdjustTokenPrivileges(token, 0, &tp, 0, std::ptr::null_mut(), std::ptr::null_mut())
        };
        let err = unsafe { GetLastError() };
        unsafe { CloseHandle(token) };
        ok_adj != 0 && err == 0
    }

    pub fn uefi_get_flip_to_boot() -> Option<bool> {
        if !enable_system_env_privilege() {
            return None;
        }
        let name: Vec<u16> = "FBSWIF".encode_utf16().chain(std::iter::once(0)).collect();
        let guid: Vec<u16> = "{D743491E-F484-4952-A87D-8D5DD189B70C}"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut buf = [0u8; 4];
        let len = unsafe {
            GetFirmwareEnvironmentVariableW(
                name.as_ptr(),
                guid.as_ptr(),
                buf.as_mut_ptr() as *mut c_void,
                4,
            )
        };
        if len >= 1 {
            Some(buf[0] != 0)
        } else {
            None
        }
    }

    pub fn uefi_set_flip_to_boot(enabled: bool) -> Result<(), u32> {
        if !enable_system_env_privilege() {
            return Err(5);
        }
        let name: Vec<u16> = "FBSWIF".encode_utf16().chain(std::iter::once(0)).collect();
        let guid: Vec<u16> = "{D743491E-F484-4952-A87D-8D5DD189B70C}"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let buf = [if enabled { 1u8 } else { 0u8 }, 0, 0, 0];
        let attrs = 0x1 | 0x2 | 0x4; // NV | BS | RT
        let ok = unsafe {
            SetFirmwareEnvironmentVariableExW(
                name.as_ptr(),
                guid.as_ptr(),
                buf.as_ptr() as *const c_void,
                4,
                attrs,
            )
        };
        if ok != 0 {
            Ok(())
        } else {
            Err(unsafe { GetLastError() })
        }
    }

    pub fn turn_off_monitors_async() {
        std::thread::spawn(|| {
            std::thread::sleep(std::time::Duration::from_millis(350));
            let mut result: usize = 0;
            unsafe {
                SendMessageTimeoutW(
                    HWND_BROADCAST,
                    WM_SYSCOMMAND,
                    SC_MONITORPOWER,
                    2 as LPARAM,
                    SMTO_ABORTIFHUNG,
                    500,
                    &mut result,
                );
            }
        });
    }

    // Minimal COM vtable helper for IMMDeviceEnumerator / IMMDeviceCollection / IMMDevice / IAudioEndpointVolume
    #[inline]
    unsafe fn vtbl_fn(obj: *mut c_void, index: usize) -> *const c_void {
        let vtbl = *(obj as *const *const *const c_void);
        *vtbl.add(index)
    }

    unsafe fn com_release(obj: *mut c_void) {
        if !obj.is_null() {
            let f: unsafe extern "system" fn(*mut c_void) -> u32 =
                std::mem::transmute(vtbl_fn(obj, 2));
            let _ = f(obj);
        }
    }

    fn with_capture_endpoints<F, R>(mut f: F) -> Result<R, String>
    where
        F: FnMut(&[*mut c_void]) -> R,
    {
        let hr_init = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_MULTITHREADED) };
        let should_uninit = hr_init == 0 || hr_init == 1; // S_OK or S_FALSE

        let mut enum_ptr: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_MM_DEVICE_ENUMERATOR,
                std::ptr::null_mut(),
                CLSCTX_ALL,
                &IID_IMM_DEVICE_ENUMERATOR,
                &mut enum_ptr,
            )
        };
        if hr < 0 || enum_ptr.is_null() {
            if should_uninit {
                unsafe { CoUninitialize() };
            }
            return Err(format!("CoCreateInstance(MMDeviceEnumerator) lỗi 0x{hr:08X}"));
        }

        let mut coll_ptr: *mut c_void = std::ptr::null_mut();
        let enum_endpoints: unsafe extern "system" fn(
            *mut c_void,
            u32,
            u32,
            *mut *mut c_void,
        ) -> i32 = unsafe { std::mem::transmute(vtbl_fn(enum_ptr, 3)) };
        let hr = unsafe { enum_endpoints(enum_ptr, E_CAPTURE, DEVICE_STATE_ACTIVE, &mut coll_ptr) };
        if hr < 0 || coll_ptr.is_null() {
            unsafe {
                com_release(enum_ptr);
                if should_uninit {
                    CoUninitialize();
                }
            }
            return Err(format!("EnumAudioEndpoints lỗi 0x{hr:08X}"));
        }

        let get_count: unsafe extern "system" fn(*mut c_void, *mut u32) -> i32 =
            unsafe { std::mem::transmute(vtbl_fn(coll_ptr, 3)) };
        let get_item: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 =
            unsafe { std::mem::transmute(vtbl_fn(coll_ptr, 4)) };

        let mut count: u32 = 0;
        let _ = unsafe { get_count(coll_ptr, &mut count) };
        let mut endpoints: Vec<*mut c_void> = Vec::new();
        for i in 0..count {
            let mut dev_ptr: *mut c_void = std::ptr::null_mut();
            if unsafe { get_item(coll_ptr, i, &mut dev_ptr) } >= 0 && !dev_ptr.is_null() {
                let activate: unsafe extern "system" fn(
                    *mut c_void,
                    *const Guid,
                    u32,
                    *mut c_void,
                    *mut *mut c_void,
                ) -> i32 = unsafe { std::mem::transmute(vtbl_fn(dev_ptr, 3)) };
                let mut ep_ptr: *mut c_void = std::ptr::null_mut();
                if unsafe {
                    activate(
                        dev_ptr,
                        &IID_IAUDIO_ENDPOINT_VOLUME,
                        CLSCTX_ALL,
                        std::ptr::null_mut(),
                        &mut ep_ptr,
                    )
                } >= 0
                    && !ep_ptr.is_null()
                {
                    endpoints.push(ep_ptr);
                }
                unsafe { com_release(dev_ptr) };
            }
        }

        let res = f(&endpoints);
        unsafe {
            for ep in endpoints {
                com_release(ep);
            }
            com_release(coll_ptr);
            com_release(enum_ptr);
            if should_uninit {
                CoUninitialize();
            }
        }
        Ok(res)
    }

    pub fn mic_get_muted() -> Option<bool> {
        let res = with_capture_endpoints(|eps| {
            if eps.is_empty() {
                return None;
            }
            let mut all_muted = true;
            for &ep in eps {
                let get_mute: unsafe extern "system" fn(*mut c_void, *mut BOOL) -> i32 =
                    unsafe { std::mem::transmute(vtbl_fn(ep, 15)) };
                let mut muted: BOOL = 0;
                if unsafe { get_mute(ep, &mut muted) } >= 0 {
                    all_muted = all_muted && (muted != 0);
                }
            }
            Some(all_muted)
        });
        res.ok().flatten()
    }

    pub fn mic_set_muted(muted: bool) -> Result<bool, String> {
        let val: BOOL = if muted { 1 } else { 0 };
        with_capture_endpoints(|eps| {
            if eps.is_empty() {
                return Err("Không tìm thấy micro đang hoạt động.".to_string());
            }
            for &ep in eps {
                let set_mute: unsafe extern "system" fn(*mut c_void, BOOL, *const c_void) -> i32 =
                    unsafe { std::mem::transmute(vtbl_fn(ep, 14)) };
                let hr = unsafe { set_mute(ep, val, std::ptr::null()) };
                if hr < 0 {
                    return Err(format!("SetMute thất bại (0x{hr:08X})"));
                }
            }
            Ok(muted)
        })?
    }

    // Dynamic NVAPI wrapper for P-States 2.0 clock delta
    pub fn nvapi_is_present() -> bool {
        let module = unsafe { LoadLibraryA(b"nvapi64.dll\0".as_ptr()) };
        if module.is_null() {
            return false;
        }
        let qi_ptr = unsafe { GetProcAddress(module, b"nvapi_QueryInterface\0".as_ptr()) };
        !qi_ptr.is_null()
    }

    pub fn nvapi_set_p0_offsets(core_mhz: i32, memory_mhz: i32) -> Result<(), String> {
        use super::{NvClockEntryV1, NvGpuPerfPstates20InfoV1, NvParamDelta, NvPstateSubEntry};

        let module = unsafe { LoadLibraryA(b"nvapi64.dll\0".as_ptr()) };
        if module.is_null() {
            return Err("Không tìm thấy nvapi64.dll.".to_string());
        }
        let qi_ptr = unsafe { GetProcAddress(module, b"nvapi_QueryInterface\0".as_ptr()) };
        if qi_ptr.is_null() {
            return Err("nvapi_QueryInterface không tồn tại.".to_string());
        }
        let qi: unsafe extern "system" fn(u32) -> *mut c_void =
            unsafe { std::mem::transmute(qi_ptr) };

        let init_ptr = unsafe { qi(0x0150_E828) };
        let unload_ptr = unsafe { qi(0xD22B_DD7E) };
        let enum_ptr = unsafe { qi(0xE5AC_921F) };
        let set_ps20_ptr = unsafe { qi(0x0F4D_AE6B) };
        if init_ptr.is_null() || enum_ptr.is_null() || set_ps20_ptr.is_null() {
            return Err("Không truy vấn được hàm NVAPI cần thiết.".to_string());
        }

        let nv_init: unsafe extern "system" fn() -> i32 = unsafe { std::mem::transmute(init_ptr) };
        let nv_enum: unsafe extern "system" fn(*mut *mut c_void, *mut u32) -> i32 =
            unsafe { std::mem::transmute(enum_ptr) };
        let nv_set: unsafe extern "system" fn(
            *mut c_void,
            *const NvGpuPerfPstates20InfoV1,
        ) -> i32 = unsafe { std::mem::transmute(set_ps20_ptr) };

        let st = unsafe { nv_init() };
        if st != 0 {
            return Err(format!("NvAPI_Initialize thất bại (mã {st})."));
        }

        let result = (|| -> Result<(), String> {
            let mut handles = [std::ptr::null_mut(); 64];
            let mut count: u32 = 0;
            let st_enum = unsafe { nv_enum(handles.as_mut_ptr(), &mut count) };
            if st_enum != 0 || count == 0 || handles[0].is_null() {
                return Err(format!("Không tìm thấy dGPU NVIDIA (mã {st_enum})."));
            }

            let mut info = NvGpuPerfPstates20InfoV1::default();
            info.num_pstates = 1;
            info.num_clocks = 2;
            info.num_base_voltages = 0;
            info.pstates[0] = NvPstateSubEntry::default();
            info.pstates[0].pstate_id = 0; // P0_3DPerformance
            info.pstates[0].clocks[0] = NvClockEntryV1 {
                domain_id: 0, // Graphics
                type_id: 0,   // Single
                bitfield: 0,
                freq_delta_khz: NvParamDelta {
                    value: core_mhz * 1000,
                    min: 0,
                    max: 0,
                },
                data: [0; 5],
            };
            info.pstates[0].clocks[1] = NvClockEntryV1 {
                domain_id: 4, // Memory
                type_id: 0,   // Single
                bitfield: 0,
                freq_delta_khz: NvParamDelta {
                    value: memory_mhz * 1000,
                    min: 0,
                    max: 0,
                },
                data: [0; 5],
            };

            let st_set = unsafe { nv_set(handles[0], &info) };
            if st_set != 0 {
                return Err(format!("NvAPI_GPU_SetPstates20 thất bại (mã {st_set})."));
            }
            Ok(())
        })();

        if !unload_ptr.is_null() {
            let nv_unload: unsafe extern "system" fn() -> i32 =
                unsafe { std::mem::transmute(unload_ptr) };
            let _ = unsafe { nv_unload() };
        }
        result
    }
}

#[cfg(not(windows))]
mod native {
    pub fn energy_ioctl(_code: u32, _value: u32) -> Result<u32, u32> {
        Err(1)
    }
    pub fn uefi_get_flip_to_boot() -> Option<bool> {
        None
    }
    pub fn uefi_set_flip_to_boot(_enabled: bool) -> Result<(), u32> {
        Err(1)
    }
    pub fn turn_off_monitors_async() {}
    pub fn mic_get_muted() -> Option<bool> {
        None
    }
    pub fn mic_set_muted(_muted: bool) -> Result<bool, String> {
        Err("Windows only".to_string())
    }
    pub fn nvapi_is_present() -> bool {
        false
    }
    pub fn nvapi_set_p0_offsets(_core_mhz: i32, _memory_mhz: i32) -> Result<(), String> {
        Err("Windows only".to_string())
    }
}

// ---------------------------------------------------------------------------
// Batched WMI snapshot for fast dashboard load
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize, Default)]
struct WmiSnapshotRaw {
    gz_exists: bool,
    smart_fan_supported: bool,
    smart_fan_mode: Option<u32>,
    gsync_supported: bool,
    gsync_status: Option<u32>,
    igpu_supported: bool,
    igpu_status: Option<u32>,
    od_supported: bool,
    od_status: Option<u32>,
    tp_supported: bool,
    tp_status: Option<u32>,
    winkey_supported: bool,
    winkey_status: Option<u32>,
    gpu_oc_supported: bool,
    cap_ids: Vec<u32>,
    other_flags: Option<u32>,
    cap_igpu_mode: Option<u32>,
    cap_flip_to_start: Option<u32>,
    cap_instant_ac: Option<u32>,
    cap_instant_pd: Option<u32>,
    light_kbd_supported: bool,
    light_kbd_level: Option<i32>,
    light_logo_supported: bool,
    light_logo_state: Option<i32>,
    nvidia_device_id: Option<String>,
    vantage_running: bool,
    legion_zone_running: bool,
}

fn fetch_wmi_snapshot() -> WmiSnapshotRaw {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$r = [ordered]@{
  gz_exists=$false; smart_fan_supported=$false; smart_fan_mode=$null
  gsync_supported=$false; gsync_status=$null
  igpu_supported=$false; igpu_status=$null
  od_supported=$false; od_status=$null
  tp_supported=$false; tp_status=$null
  winkey_supported=$false; winkey_status=$null
  gpu_oc_supported=$false
  cap_ids=@(); other_flags=$null
  cap_igpu_mode=$null; cap_flip_to_start=$null; cap_instant_ac=$null; cap_instant_pd=$null
  light_kbd_supported=$false; light_kbd_level=$null
  light_logo_supported=$false; light_logo_state=$null
  nvidia_device_id=$null; vantage_running=$false; legion_zone_running=$false
}
$gz = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_GAMEZONE_DATA
if ($gz) {
  $r.gz_exists = $true
  $sf = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportSmartFan).Data
  if ($sf -gt 0) { $r.smart_fan_supported = $true; $r.smart_fan_mode = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetSmartFanMode).Data }
  $gs = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportGSync).Data
  if ($gs -gt 0) { $r.gsync_supported = $true; $r.gsync_status = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetGSyncStatus).Data }
  $ig = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportIGPUMode).Data
  if ($ig -gt 0) { $r.igpu_supported = $true; $r.igpu_status = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetIGPUModeStatus).Data }
  $od = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportOD).Data
  if ($od -gt 0) { $r.od_supported = $true; $r.od_status = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetODStatus).Data }
  $tp = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportDisableTP).Data
  if ($tp -gt 0) { $r.tp_supported = $true; $r.tp_status = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetTPStatus).Data }
  $wk = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportDisableWinKey).Data
  if ($wk -gt 0) { $r.winkey_supported = $true; $r.winkey_status = [uint32](Invoke-CimMethod -InputObject $gz -MethodName GetWinKeyStatus).Data }
  $oc = (Invoke-CimMethod -InputObject $gz -MethodName IsSupportGpuOC).Data
  if ($oc -gt 0) { $r.gpu_oc_supported = $true }
}
$caps = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_CAPABILITY_DATA_00
if ($caps) { $r.cap_ids = @($caps | ForEach-Object { [uint32]$_.IDs }) }
$om = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_OTHER_METHOD
if ($om) {
  $fl = Invoke-CimMethod -InputObject $om -MethodName Get_Device_Current_Support_Feature
  if ($null -ne $fl.Flag) { $r.other_flags = [uint32]$fl.Flag }
  if ($r.cap_ids -contains [uint32]0x00010000) {
    $v = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]0x00010000}
    if ($null -ne $v.Value) { $r.cap_igpu_mode = [uint32]$v.Value }
  }
  if ($r.cap_ids -contains [uint32]0x00030000) {
    $v = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]0x00030000}
    if ($null -ne $v.Value) { $r.cap_flip_to_start = [uint32]$v.Value }
  }
  if ($r.cap_ids -contains [uint32]0x03010001) {
    $v = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]0x03010001}
    if ($null -ne $v.Value) { $r.cap_instant_ac = [uint32]$v.Value }
  }
  if ($r.cap_ids -contains [uint32]0x03010002) {
    $v = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]0x03010002}
    if ($null -ne $v.Value) { $r.cap_instant_pd = [uint32]$v.Value }
  }
}
$ld = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_LIGHTING_DATA
$lm = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_LIGHTING_METHOD
if ($ld -and $lm) {
  $kbd = $ld | Where-Object { $_.Lighting_ID -eq 0 -and $_.Control_Interface -eq 0 -and $_.Lighting_Type -eq 1 }
  if ($kbd) {
    $st = Invoke-CimMethod -InputObject $lm -MethodName Get_Lighting_Current_Status -Arguments @{Lighting_ID=0}
    if ($null -ne $st.Current_Brightness_Level) { $r.light_kbd_supported = $true; $r.light_kbd_level = [int]$st.Current_Brightness_Level }
  }
  $logo = $ld | Where-Object { $_.Lighting_ID -eq 3 -and $_.Control_Interface -eq 1 -and $_.Lighting_Type -eq 0 }
  if ($logo) {
    $st = Invoke-CimMethod -InputObject $lm -MethodName Get_Lighting_Current_Status -Arguments @{Lighting_ID=3}
    if ($null -ne $st.Current_State_Type) { $r.light_logo_supported = $true; $r.light_logo_state = [int]$st.Current_State_Type }
  }
}
$nv = Get-CimInstance -ClassName Win32_PnPEntity -Filter "PNPDeviceID LIKE 'PCI\\VEN_10DE%' AND PNPClass = 'Display'" | Select-Object -First 1
if ($nv) { $r.nvidia_device_id = $nv.DeviceID }
$r.vantage_running = [bool](Get-Service -Name 'LenovoVantageService','ImControllerService' | Where-Object { $_.Status -eq 'Running' })
$r.legion_zone_running = [bool](Get-Process -Name 'LegionZone','LZMain' | Select-Object -First 1)
$r | ConvertTo-Json -Compress -Depth 4
"#;
    let Ok(out) = run_ps(script) else {
        return WmiSnapshotRaw::default();
    };
    if !out.status.success() {
        return WmiSnapshotRaw::default();
    }
    let text = String::from_utf8_lossy(&out.stdout);
    serde_json::from_str(text.trim()).unwrap_or_default()
}

pub fn get_dgpu_status(device_id: Option<String>) -> DgpuStatusDto {
    let mut dto = DgpuStatusDto {
        available: device_id.is_some(),
        state: "Unknown".to_string(),
        pstate: None,
        name: None,
        device_id: device_id.clone(),
        temperature_c: None,
        power_w: None,
        active_apps: Vec::new(),
    };

    if let Ok(out) = run_exe(
        "nvidia-smi",
        &[
            "--query-gpu=name,pstate,temperature.gpu,power.draw",
            "--format=csv,noheader,nounits",
        ],
    ) {
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            if let Some(first) = stdout.lines().next() {
                let parts: Vec<&str> = first.split(',').map(|s| s.trim()).collect();
                if parts.len() >= 4 {
                    dto.available = true;
                    dto.name = Some(parts[0].to_string());
                    dto.pstate = Some(parts[1].to_string());
                    dto.temperature_c = parts[2].parse::<i32>().ok();
                    dto.power_w = if parts[3].is_empty() || parts[3].contains("N/A") {
                        None
                    } else {
                        Some(parts[3].to_string())
                    };
                    dto.state = "Active".to_string();
                }
            }
        } else if device_id.is_some() {
            dto.state = "PoweredOff".to_string();
        }
    } else if device_id.is_some() {
        dto.state = "Inactive".to_string();
    } else {
        dto.state = "NotFound".to_string();
    }

    if let Ok(out) = run_exe(
        "nvidia-smi",
        &[
            "--query-compute-apps=pid,process_name",
            "--format=csv,noheader",
        ],
    ) {
        if out.status.success() {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                let t = line.trim();
                if !t.is_empty() {
                    dto.active_apps.push(t.to_string());
                }
            }
        }
    }
    if dto.state == "Active" && dto.active_apps.is_empty() && dto.pstate.as_deref() == Some("P8") {
        dto.state = "Inactive".to_string();
    }
    dto
}

pub fn get_lenovo_full_status() -> LenovoFullStatus {
    let specs = win_hw::get_system_specs();
    let is_lenovo = specs.detected_oem == DetectedOem::Lenovo;
    if !is_lenovo {
        return LenovoFullStatus {
            is_lenovo: false,
            model_name: specs.model,
            manufacturer: specs.manufacturer,
            power_mode_supported: false,
            power_mode: None,
            custom_mode_supported: false,
            battery_mode_supported: false,
            battery_mode: None,
            battery_night_charge_supported: false,
            battery_night_charge: None,
            always_on_usb_supported: false,
            always_on_usb: None,
            instant_boot_supported: false,
            instant_boot: None,
            flip_to_boot_supported: false,
            flip_to_boot: None,
            overdrive_supported: false,
            overdrive_enabled: None,
            display: win_hw::get_display_refresh_info().ok(),
            hybrid_mode_supported: false,
            hybrid_mode: None,
            dgpu_supported_modes: Vec::new(),
            dgpu: DgpuStatusDto {
                available: false,
                state: "NotFound".to_string(),
                pstate: None,
                name: None,
                device_id: None,
                temperature_c: None,
                power_w: None,
                active_apps: Vec::new(),
            },
            gpu_oc: GpuOcStatusDto {
                supported: false,
                enabled: false,
                core_delta_mhz: 0,
                memory_delta_mhz: 0,
                max_core_delta_mhz: 500,
                max_memory_delta_mhz: 1500,
                message: None,
            },
            mic_supported: false,
            mic_muted: None,
            keyboard_backlight_supported: false,
            keyboard_backlight: None,
            panel_logo_supported: false,
            panel_logo_enabled: None,
            touchpad_lock_supported: false,
            touchpad_locked: None,
            fn_lock_supported: false,
            fn_locked: None,
            win_key_lock_supported: false,
            win_key_locked: None,
            vantage_running: false,
            legion_zone_running: false,
            message: Some("Thiết bị không phải Lenovo Legion/LOQ.".to_string()),
        };
    }

    let wmi = fetch_wmi_snapshot();

    // EnergyDrv native IOCTLs
    let (battery_mode_supported, battery_mode) = match native::energy_ioctl(
        IOCTL_ENERGY_BATTERY_CHARGE_MODE,
        0xFF,
    )
    .map_err(|code| CoreError::System(format!("EnergyDrv code {code}")))
    .and_then(win_hw::lenovo_parse_battery_state)
    {
        Ok(m) => (true, Some(m)),
        Err(_) => (false, None),
    };

    let (battery_night_charge_supported, battery_night_charge) = match native::energy_ioctl(
        IOCTL_ENERGY_BATTERY_NIGHT_CHARGE,
        0x11,
    )
    .map_err(|code| CoreError::System(format!("EnergyDrv code {code}")))
    .and_then(parse_battery_night_charge)
    {
        Ok(v) => (true, Some(v)),
        Err(_) => (false, None),
    };

    let (always_on_usb_supported, always_on_usb, fn_lock_supported, fn_locked) =
        match native::energy_ioctl(IOCTL_ENERGY_SETTINGS, 0x2) {
            Ok(raw) => (
                true,
                Some(parse_always_on_usb(raw)),
                true,
                Some(parse_fn_lock(raw)),
            ),
            Err(_) => (false, None, false, None),
        };

    // Keyboard backlight: EnergyDrv first, WMI fallback
    let (keyboard_backlight_supported, keyboard_backlight) = match native::energy_ioctl(
        IOCTL_ENERGY_KEYBOARD,
        0x1,
    ) {
        Ok(chk) if is_white_kbd_driver_supported(chk) => {
            match native::energy_ioctl(IOCTL_ENERGY_KEYBOARD, 0x22)
                .map_err(|c| CoreError::System(format!("{c}")))
                .and_then(parse_white_kbd_backlight)
            {
                Ok(m) => (true, Some(m)),
                Err(_) => (false, None),
            }
        }
        _ if wmi.light_kbd_supported => {
            let mode = match wmi.light_kbd_level.unwrap_or(1) {
                2 => WhiteKeyboardBacklightMode::Low,
                3 => WhiteKeyboardBacklightMode::High,
                _ => WhiteKeyboardBacklightMode::Off,
            };
            (true, Some(mode))
        }
        _ => (false, None),
    };

    // Instant Boot (Capability V2 or Flags)
    let (instant_boot_supported, instant_boot) = match (wmi.cap_instant_ac, wmi.cap_instant_pd) {
        (Some(ac), Some(pd)) => (true, Some(pack_instant_boot(ac != 0, pd != 0))),
        _ => {
            if let Some(flags) = wmi.other_flags {
                let ac = ((flags >> 5) & 1) != 0;
                let pd = ((flags >> 6) & 1) != 0;
                (true, Some(pack_instant_boot(ac, pd)))
            } else {
                (false, None)
            }
        }
    };

    // Flip to Boot (Capability V2 or UEFI)
    let (flip_to_boot_supported, flip_to_boot) = if let Some(v) = wmi.cap_flip_to_start {
        (true, Some(v != 0))
    } else if let Some(v) = native::uefi_get_flip_to_boot() {
        (true, Some(v))
    } else {
        (false, None)
    };

    // Hybrid Mode
    let has_igpu = wmi.igpu_supported || wmi.cap_igpu_mode.is_some();
    let has_gsync = wmi.gsync_supported;
    let hybrid_mode_supported = has_igpu || has_gsync;
    let dgpu_supported_modes = match (has_gsync, has_igpu) {
        (true, true) => vec![
            HybridMode::Hybrid,
            HybridMode::HybridIgpuOnly,
            HybridMode::HybridAuto,
            HybridMode::DgpuOnly,
        ],
        (false, true) => vec![
            HybridMode::Hybrid,
            HybridMode::HybridIgpuOnly,
            HybridMode::HybridAuto,
        ],
        (true, false) => vec![HybridMode::Hybrid, HybridMode::DgpuOnly],
        (false, false) => Vec::new(),
    };
    let hybrid_mode = if hybrid_mode_supported {
        let gsync_on = wmi.gsync_status.unwrap_or(0) == 0; // LLT: GetGSyncStatus returns 0 when dGPU GSync is ON (Hybrid OFF)
        let igpu_raw = wmi.cap_igpu_mode.or(wmi.igpu_status).unwrap_or(0);
        Some(pack_hybrid_mode(has_gsync && gsync_on, igpu_raw))
    } else {
        None
    };

    let custom_mode_supported = wmi.smart_fan_supported
        && (wmi.cap_ids.contains(&CAP_CPU_LONG_TERM_POWER_LIMIT)
            || wmi.cap_ids.iter().any(|&id| (id & 0xFFFF_00FF) == (CAP_CPU_LONG_TERM_POWER_LIMIT & 0xFFFF_00FF))
            || wmi.smart_fan_mode == Some(255)
            || wmi.gz_exists);

    let dgpu = get_dgpu_status(wmi.nvidia_device_id);
    let stored_oc = load_stored_gpu_oc();
    let nvapi_ok = native::nvapi_is_present();
    let gpu_oc = GpuOcStatusDto {
        supported: wmi.gpu_oc_supported && nvapi_ok,
        enabled: stored_oc.enabled && wmi.gpu_oc_supported && nvapi_ok,
        core_delta_mhz: stored_oc.core_delta_mhz,
        memory_delta_mhz: stored_oc.memory_delta_mhz,
        max_core_delta_mhz: 500,
        max_memory_delta_mhz: 1500,
        message: if !nvapi_ok {
            Some("Không tìm thấy driver NVIDIA (nvapi64.dll).".to_string())
        } else if !wmi.gpu_oc_supported {
            Some("Firmware máy này không báo hỗ trợ GPU Overclock.".to_string())
        } else {
            None
        },
    };

    let mic_muted = native::mic_get_muted();
    let message = if !wmi.gz_exists && !battery_mode_supported && !always_on_usb_supported {
        Some("Không tìm thấy EnergyDrv hoặc LENOVO_GAMEZONE_DATA (hãy chạy bằng quyền Admin & cài driver Lenovo).".to_string())
    } else {
        None
    };

    LenovoFullStatus {
        is_lenovo: true,
        model_name: specs.model,
        manufacturer: specs.manufacturer,
        power_mode_supported: wmi.smart_fan_supported,
        power_mode: wmi.smart_fan_mode.and_then(LenovoPowerMode::from_wmi_code),
        custom_mode_supported,
        battery_mode_supported,
        battery_mode,
        battery_night_charge_supported,
        battery_night_charge,
        always_on_usb_supported,
        always_on_usb,
        instant_boot_supported,
        instant_boot,
        flip_to_boot_supported,
        flip_to_boot,
        overdrive_supported: wmi.od_supported,
        overdrive_enabled: wmi.od_status.map(|v| v != 0),
        display: win_hw::get_display_refresh_info().ok(),
        hybrid_mode_supported,
        hybrid_mode,
        dgpu_supported_modes,
        dgpu,
        gpu_oc,
        mic_supported: mic_muted.is_some(),
        mic_muted,
        keyboard_backlight_supported,
        keyboard_backlight,
        panel_logo_supported: wmi.light_logo_supported,
        panel_logo_enabled: wmi.light_logo_state.map(|v| v != 0),
        touchpad_lock_supported: wmi.tp_supported,
        touchpad_locked: wmi.tp_status.map(|v| v != 0),
        fn_lock_supported,
        fn_locked,
        win_key_lock_supported: wmi.winkey_supported,
        win_key_locked: wmi.winkey_status.map(|v| v != 0),
        vantage_running: wmi.vantage_running,
        legion_zone_running: wmi.legion_zone_running,
        message,
    }
}

// ---------------------------------------------------------------------------
// Setters for all Lenovo dashboard controls
// ---------------------------------------------------------------------------

fn gamezone_set(method: &str, arg_name: &str, val: u32) -> Result<(), CoreError> {
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_GAMEZONE_DATA -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName {method} -Arguments @{{{arg_name}={val}}} -ErrorAction Stop | Out-Null"
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!(
            "LENOVO_GAMEZONE_DATA.{method}({val}) thất bại: {err}"
        )));
    }
    Ok(())
}

fn other_method_set_feature(cap_id: u32, val: i32) -> Result<(), CoreError> {
    let raw_id = cap_id & 0xFFFF_00FF;
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_OTHER_METHOD -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName SetFeatureValue -Arguments @{{IDs=[uint32]{raw_id};value={val}}} -ErrorAction Stop | Out-Null"
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!(
            "SetFeatureValue(0x{raw_id:08X}, {val}) thất bại: {err}"
        )));
    }
    Ok(())
}

pub fn set_power_mode(mode: LenovoPowerMode) -> Result<LenovoPowerMode, CoreError> {
    gamezone_set("SetSmartFanMode", "Data", mode.to_wmi_code())?;
    Ok(mode)
}

pub fn set_battery_night_charge(enabled: bool) -> Result<bool, CoreError> {
    let cmd = battery_night_charge_command(enabled);
    native::energy_ioctl(IOCTL_ENERGY_BATTERY_NIGHT_CHARGE, cmd)
        .map_err(|code| CoreError::System(format!("Đặt sạc pin qua đêm thất bại (EnergyDrv mã {code}).")))?;
    Ok(enabled)
}

pub fn set_always_on_usb(mode: AlwaysOnUsbMode) -> Result<AlwaysOnUsbMode, CoreError> {
    for &cmd in always_on_usb_commands(mode) {
        native::energy_ioctl(IOCTL_ENERGY_SETTINGS, cmd)
            .map_err(|code| CoreError::System(format!("Đặt Always-On USB thất bại (EnergyDrv mã {code}).")))?;
    }
    Ok(mode)
}

pub fn set_fn_lock(enabled: bool) -> Result<bool, CoreError> {
    let cmd = fn_lock_command(enabled);
    native::energy_ioctl(IOCTL_ENERGY_SETTINGS, cmd)
        .map_err(|code| CoreError::System(format!("Đặt Fn Lock thất bại (EnergyDrv mã {code}).")))?;
    Ok(enabled)
}

pub fn set_instant_boot(mode: InstantBootMode) -> Result<InstantBootMode, CoreError> {
    let (ac, pd) = unpack_instant_boot(mode);
    let cap_res = other_method_set_feature(CAP_INSTANT_BOOT_AC, ac as i32)
        .and_then(|_| other_method_set_feature(CAP_INSTANT_BOOT_USB_PD, pd as i32));
    if cap_res.is_ok() {
        return Ok(mode);
    }
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_OTHER_METHOD -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName Set_Device_Current_Support_Feature -Arguments @{{FunctionID=5;value={}}} -ErrorAction Stop | Out-Null; \
         Invoke-CimMethod -InputObject $inst -MethodName Set_Device_Current_Support_Feature -Arguments @{{FunctionID=6;value={}}} -ErrorAction Stop | Out-Null",
        ac as u32, pd as u32
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!("Đặt Instant Boot thất bại: {err}")));
    }
    Ok(mode)
}

pub fn set_flip_to_boot(enabled: bool) -> Result<bool, CoreError> {
    if other_method_set_feature(CAP_FLIP_TO_START, enabled as i32).is_ok() {
        return Ok(enabled);
    }
    native::uefi_set_flip_to_boot(enabled)
        .map_err(|code| CoreError::System(format!("Đặt Flip to Boot thất bại (UEFI mã {code}, cần quyền Admin).")))?;
    Ok(enabled)
}

pub fn set_hybrid_mode(mode: HybridMode) -> Result<HybridMode, CoreError> {
    let (gsync_on, igpu_mode) = unpack_hybrid_mode(mode);
    // Note: in Lenovo GameZone WMI, SetGSyncStatus(1) = Hybrid ON (GSync Off), SetGSyncStatus(0) = dGPU Only (GSync On)
    let gsync_arg = if gsync_on == 1 { 0 } else { 1 };
    let _ = gamezone_set("SetGSyncStatus", "Data", gsync_arg);
    if other_method_set_feature(CAP_IGPU_MODE, igpu_mode as i32).is_err() {
        let _ = gamezone_set("SetIGPUModeStatus", "mode", igpu_mode);
    }
    Ok(mode)
}

pub fn set_keyboard_backlight(
    mode: WhiteKeyboardBacklightMode,
) -> Result<WhiteKeyboardBacklightMode, CoreError> {
    if let Ok(chk) = native::energy_ioctl(IOCTL_ENERGY_KEYBOARD, 0x1) {
        if is_white_kbd_driver_supported(chk) {
            native::energy_ioctl(IOCTL_ENERGY_KEYBOARD, white_kbd_backlight_command(mode))
                .map_err(|c| CoreError::System(format!("Đặt đèn bàn phím thất bại (mã {c}).")))?;
            return Ok(mode);
        }
    }
    let level = match mode {
        WhiteKeyboardBacklightMode::Off => 1,
        WhiteKeyboardBacklightMode::Low => 2,
        WhiteKeyboardBacklightMode::High => 3,
    };
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_LIGHTING_METHOD -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName Set_Lighting_Current_Status -Arguments @{{Lighting_ID=0;Current_State_Type=0;Current_Brightness_Level={level}}} -ErrorAction Stop | Out-Null"
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!("Đặt đèn bàn phím thất bại: {err}")));
    }
    Ok(mode)
}

pub fn set_panel_logo(enabled: bool) -> Result<bool, CoreError> {
    let st = if enabled { 1 } else { 0 };
    let script = format!(
        "$inst = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_LIGHTING_METHOD -ErrorAction Stop; \
         Invoke-CimMethod -InputObject $inst -MethodName Set_Lighting_Current_Status -Arguments @{{Lighting_ID=3;Current_State_Type={st};Current_Brightness_Level=0}} -ErrorAction Stop | Out-Null"
    );
    let out = run_ps(&script)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(CoreError::System(format!("Đặt đèn logo thất bại: {err}")));
    }
    Ok(enabled)
}

pub fn set_touchpad_lock(enabled: bool) -> Result<bool, CoreError> {
    gamezone_set("SetTPStatus", "Data", if enabled { 1 } else { 0 })?;
    Ok(enabled)
}

pub fn set_win_key_lock(enabled: bool) -> Result<bool, CoreError> {
    gamezone_set("SetWinKeyStatus", "Data", if enabled { 1 } else { 0 })?;
    Ok(enabled)
}

pub fn turn_off_monitors() {
    native::turn_off_monitors_async();
}

pub fn set_microphone_muted(muted: bool) -> Result<bool, CoreError> {
    native::mic_set_muted(muted).map_err(CoreError::System)
}

pub fn restart_dgpu() -> Result<String, CoreError> {
    let wmi = fetch_wmi_snapshot();
    let Some(dev_id) = wmi.nvidia_device_id else {
        return Err(CoreError::System("Không tìm thấy GPU rời NVIDIA.".to_string()));
    };
    if !dev_id.to_ascii_uppercase().starts_with(r"PCI\VEN_10DE") {
        return Err(CoreError::Validation(format!(
            "DeviceID không hợp lệ cho GPU rời: {dev_id}"
        )));
    }
    let out = run_exe("pnputil", &["/restart-device", &dev_id])?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&out.stdout).trim().to_string();
        let detail = if err.is_empty() { stdout } else { err };
        return Err(CoreError::System(format!(
            "Khởi động lại dGPU thất bại (cần quyền Admin): {detail}"
        )));
    }
    Ok("Đã khởi động lại GPU rời.".to_string())
}

pub fn kill_dgpu_apps() -> Result<u32, CoreError> {
    let out = run_exe(
        "nvidia-smi",
        &[
            "--query-compute-apps=pid,process_name",
            "--format=csv,noheader",
        ],
    )?;
    if !out.status.success() {
        return Ok(0);
    }
    let mut killed: u32 = 0;
    for line in String::from_utf8_lossy(&out.stdout).lines() {
        let mut parts = line.splitn(2, ',');
        let Some(pid_str) = parts.next() else {
            continue;
        };
        let proc_name = parts.next().unwrap_or("").trim();
        let Ok(pid) = pid_str.trim().parse::<u32>() else {
            continue;
        };
        if is_protected_process(proc_name) {
            continue;
        }
        let pid_arg = pid.to_string();
        if let Ok(ko) = run_exe("taskkill", &["/F", "/PID", &pid_arg]) {
            if ko.status.success() {
                killed += 1;
            }
        }
    }
    Ok(killed)
}

pub fn set_gpu_oc(
    enabled: bool,
    core_delta_mhz: i32,
    memory_delta_mhz: i32,
) -> Result<GpuOcStatusDto, CoreError> {
    let clamped_core = core_delta_mhz.clamp(0, 500);
    let clamped_mem = memory_delta_mhz.clamp(0, 1500);
    let (apply_core, apply_mem) = if enabled {
        (clamped_core, clamped_mem)
    } else {
        (0, 0)
    };

    native::nvapi_set_p0_offsets(apply_core, apply_mem).map_err(|e| {
        // Zero-Brick safety: reset persisted OC state if driver rejects offsets
        save_stored_gpu_oc(&StoredGpuOc::default());
        CoreError::System(e)
    })?;

    save_stored_gpu_oc(&StoredGpuOc {
        enabled,
        core_delta_mhz: clamped_core,
        memory_delta_mhz: clamped_mem,
    });

    Ok(GpuOcStatusDto {
        supported: true,
        enabled,
        core_delta_mhz: clamped_core,
        memory_delta_mhz: clamped_mem,
        max_core_delta_mhz: 500,
        max_memory_delta_mhz: 1500,
        message: None,
    })
}

// ---------------------------------------------------------------------------
// Custom Mode (GodMode V2 / V1) read, save, apply, delete
// ---------------------------------------------------------------------------

fn cap_meta(cap_id: u32) -> Option<(&'static str, &'static str)> {
    match cap_id & 0xFFFF_00FF {
        0x0102_0000 => Some(("CPULongTermPowerLimit", "W")),
        0x0101_0000 => Some(("CPUShortTermPowerLimit", "W")),
        0x0103_0000 => Some(("CPUPeakPowerLimit", "W")),
        0x0106_0000 => Some(("CPUCrossLoadingPowerLimit", "W")),
        0x0104_0000 => Some(("CPUTemperatureLimit", "°C")),
        0x0105_0000 => Some(("APUsPPTPowerLimit", "W")),
        0x0107_0000 => Some(("CPUPL1Tau", "s")),
        0x0201_0000 => Some(("GPUPowerBoost", "W")),
        0x0202_0000 => Some(("GPUConfigurableTGP", "W")),
        0x0203_0000 => Some(("GPUTemperatureLimit", "°C")),
        0x0204_0000 => Some(("GPUTotalPowerAcOffset", "W")),
        0x020B_0000 => Some(("GPUToCPUDynamicBoost", "W")),
        _ => None,
    }
}

fn cap_id_from_name(name: &str) -> Option<u32> {
    match name {
        "CPULongTermPowerLimit" => Some(CAP_CPU_LONG_TERM_POWER_LIMIT),
        "CPUShortTermPowerLimit" => Some(CAP_CPU_SHORT_TERM_POWER_LIMIT),
        "CPUPeakPowerLimit" => Some(CAP_CPU_PEAK_POWER_LIMIT),
        "CPUCrossLoadingPowerLimit" => Some(CAP_CPU_CROSS_LOADING_POWER_LIMIT),
        "CPUTemperatureLimit" => Some(CAP_CPU_TEMPERATURE_LIMIT),
        "APUsPPTPowerLimit" => Some(CAP_APU_SPPT_POWER_LIMIT),
        "CPUPL1Tau" => Some(CAP_CPU_PL1_TAU),
        "GPUPowerBoost" => Some(CAP_GPU_POWER_BOOST),
        "GPUConfigurableTGP" => Some(CAP_GPU_CONFIGURABLE_TGP),
        "GPUTemperatureLimit" => Some(CAP_GPU_TEMPERATURE_LIMIT),
        "GPUTotalPowerAcOffset" => Some(CAP_GPU_TOTAL_POWER_AC_OFFSET),
        "GPUToCPUDynamicBoost" => Some(CAP_GPU_TO_CPU_DYNAMIC_BOOST),
        _ => None,
    }
}

#[derive(Debug, Deserialize, Default)]
struct RawCap01 {
    id: u32,
    default_value: i32,
    min: i32,
    max: i32,
    step: i32,
}

#[derive(Debug, Deserialize, Default)]
struct RawDiscrete {
    id: u32,
    value: i32,
}

#[derive(Debug, Deserialize, Default)]
struct RawFanTable {
    mode: i32,
    fan_id: u8,
    sensor_id: u8,
    fan_data: Vec<u16>,
    sensor_data: Vec<u16>,
}

#[derive(Debug, Deserialize, Default)]
struct RawCustomModeDump {
    caps: Vec<RawCap01>,
    discrete: Vec<RawDiscrete>,
    current: BTreeMap<String, i32>,
    fan_tables: Vec<RawFanTable>,
    fan_full_speed: bool,
    vantage_running: bool,
    legion_zone_running: bool,
}

pub fn get_lenovo_custom_mode_state() -> LenovoCustomModeState {
    let script = r#"
$ErrorActionPreference = 'SilentlyContinue'
$r = [ordered]@{
  caps=@(); discrete=@(); current=@{}; fan_tables=@()
  fan_full_speed=$false; vantage_running=$false; legion_zone_running=$false
}
$c01 = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_CAPABILITY_DATA_01
if ($c01) {
  $r.caps = @($c01 | ForEach-Object {
    @{ id=[uint32]$_.IDs; default_value=[int]$_.DefaultValue; min=[int]$_.MinValue; max=[int]$_.MaxValue; step=[int]$_.Step }
  })
}
$disc = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_DISCRETE_DATA
if ($disc) {
  $r.discrete = @($disc | ForEach-Object { @{ id=[uint32]$_.IDs; value=[int]$_.Value } })
}
$om = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_OTHER_METHOD
if ($om) {
  $ids = @(0x01020000,0x01010000,0x01030000,0x01060000,0x01040000,0x01050000,0x01070000,0x02010000,0x02020000,0x02030000,0x02040000,0x020B0000)
  foreach ($id in $ids) {
    $res = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]$id}
    if ($null -ne $res.Value) { $r.current["$id"] = [int]$res.Value }
  }
  $ffs = Invoke-CimMethod -InputObject $om -MethodName GetFeatureValue -Arguments @{IDs=[uint32]0x04020000}
  if ($null -ne $ffs.Value) { $r.fan_full_speed = ([int]$ffs.Value -ne 0) }
}
$ft = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_FAN_TABLE_DATA
if ($ft) {
  $r.fan_tables = @($ft | ForEach-Object {
    @{ mode=[int]($_.Mode); fan_id=[int]$_.Fan_Id; sensor_id=[int]$_.Sensor_ID; fan_data=@($_.FanTable_Data); sensor_data=@($_.SensorTable_Data) }
  })
}
$r.vantage_running = [bool](Get-Service -Name 'LenovoVantageService','ImControllerService' | Where-Object { $_.Status -eq 'Running' })
$r.legion_zone_running = [bool](Get-Process -Name 'LegionZone','LZMain' | Select-Object -First 1)
$r | ConvertTo-Json -Compress -Depth 5
"#;
    let dump: RawCustomModeDump = run_ps(script)
        .ok()
        .filter(|o| o.status.success())
        .and_then(|o| serde_json::from_str(String::from_utf8_lossy(&o.stdout).trim()).ok())
        .unwrap_or_default();

    let is_v2 = !dump.caps.is_empty();
    let mut discrete_map: BTreeMap<u32, Vec<i32>> = BTreeMap::new();
    for d in &dump.discrete {
        let base_id = d.id & 0xFFFF_00FF;
        discrete_map.entry(base_id).or_default().push(d.value);
    }

    let mut seen_ids = std::collections::BTreeSet::new();
    let mut capabilities = Vec::new();
    let mut quiet_defaults = BTreeMap::new();
    let mut bal_defaults = BTreeMap::new();
    let mut perf_defaults = BTreeMap::new();

    for c in &dump.caps {
        let base_id = c.id & 0xFFFF_00FF;
        let mode_byte = (c.id >> 8) & 0xFF;
        if let Some((name, unit)) = cap_meta(base_id) {
            match mode_byte {
                1 => {
                    quiet_defaults.insert(name.to_string(), c.default_value);
                }
                2 => {
                    bal_defaults.insert(name.to_string(), c.default_value);
                }
                3 => {
                    perf_defaults.insert(name.to_string(), c.default_value);
                }
                _ => {}
            }
            if seen_ids.insert(base_id) {
                let mut steps = discrete_map.get(&base_id).cloned().unwrap_or_default();
                steps.sort();
                steps.dedup();
                if c.step == 0 && steps.is_empty() {
                    continue;
                }
                let cur = dump
                    .current
                    .get(&base_id.to_string())
                    .copied()
                    .unwrap_or(c.default_value);
                capabilities.push(StepperValueDto {
                    id: name.to_string(),
                    value: cur,
                    min: c.min,
                    max: c.max,
                    step: c.step.max(if steps.is_empty() { 1 } else { 0 }),
                    default_value: Some(c.default_value),
                    steps,
                    unit: unit.to_string(),
                });
            }
        }
    }

    let mut fan_tables = Vec::new();
    let mut fan_temps = vec![40, 45, 50, 55, 60, 65, 70, 75, 80, 85];
    for ft in &dump.fan_tables {
        // In V2 (GodModeControllerV2), Mode == 255 is Custom (GodMode); skip other modes if labeled.
        if is_v2 && ft.mode > 0 && ft.mode != 255 {
            continue;
        }
        if ft.sensor_data.len() == 10 && ft.fan_data.len() == 10 {
            let label = if is_v2 {
                match (ft.fan_id, ft.sensor_id) {
                    (1, 4) => "CPU",
                    (1, 1) => "CPU Sensor",
                    (2, 5) => "GPU",
                    (3, 5) => "GPU 2",
                    _ => "Fan",
                }
            } else {
                match (ft.fan_id, ft.sensor_id) {
                    (0, 3) => "CPU",
                    (0, 0) => "CPU Sensor",
                    (1, 4) => "GPU",
                    _ => "Fan",
                }
            };
            if fan_tables.is_empty() {
                fan_temps = ft.sensor_data.clone();
            }
            fan_tables.push(FanTableDataDto {
                fan_id: ft.fan_id,
                sensor_id: ft.sensor_id,
                label: label.to_string(),
                temps: ft.sensor_data.clone(),
                speeds: ft.fan_data.clone(),
            });
        }
    }

    let min_levels = if is_v2 {
        FAN_TABLE_MIN_V2.to_vec()
    } else {
        FAN_TABLE_MIN_V1.to_vec()
    };
    let default_levels = FAN_TABLE_DEFAULT.to_vec();

    let (active_preset_id, presets) = if let Some(stored) = load_stored_presets() {
        if !stored.presets.is_empty() {
            (stored.active_preset_id, stored.presets)
        } else {
            let def_id = Uuid::new_v4().to_string();
            let values: BTreeMap<String, i32> =
                capabilities.iter().map(|c| (c.id.clone(), c.value)).collect();
            (
                def_id.clone(),
                vec![LenovoCustomPresetDto {
                    id: def_id,
                    name: "Default".to_string(),
                    values,
                    fan_levels: default_levels.clone(),
                    fan_full_speed: dump.fan_full_speed,
                }],
            )
        }
    } else {
        let def_id = Uuid::new_v4().to_string();
        let values: BTreeMap<String, i32> =
            capabilities.iter().map(|c| (c.id.clone(), c.value)).collect();
        (
            def_id.clone(),
            vec![LenovoCustomPresetDto {
                id: def_id,
                name: "Default".to_string(),
                values,
                fan_levels: default_levels.clone(),
                fan_full_speed: dump.fan_full_speed,
            }],
        )
    };

    let mode_defaults = vec![
        LenovoModeDefaultsDto {
            mode: "Quiet".to_string(),
            values: quiet_defaults,
        },
        LenovoModeDefaultsDto {
            mode: "Balanced".to_string(),
            values: bal_defaults,
        },
        LenovoModeDefaultsDto {
            mode: "Performance".to_string(),
            values: perf_defaults,
        },
    ];

    let supported = !capabilities.is_empty() || !fan_tables.is_empty();
    let message = if !supported {
        Some("Không đọc được LENOVO_CAPABILITY_DATA_01 (máy có thể chưa hỗ trợ Custom Mode hoặc cần chạy bằng quyền Admin).".to_string())
    } else {
        None
    };

    LenovoCustomModeState {
        supported,
        is_v2,
        active_preset_id,
        presets,
        capabilities,
        fan_min_levels: min_levels,
        fan_default_levels: default_levels,
        fan_temps,
        fan_tables,
        fan_full_speed: dump.fan_full_speed,
        mode_defaults,
        vantage_running: dump.vantage_running,
        legion_zone_running: dump.legion_zone_running,
        message,
    }
}

pub fn save_apply_lenovo_custom_mode(
    payload: LenovoCustomModeSavePayload,
    apply_now: bool,
) -> Result<LenovoCustomModeState, CoreError> {
    if payload.presets.is_empty() {
        return Err(CoreError::Validation(
            "Danh sách preset không được rỗng.".to_string(),
        ));
    }
    save_stored_presets(&payload)?;

    if apply_now {
        let active = payload
            .presets
            .iter()
            .find(|p| p.id == payload.active_preset_id)
            .ok_or_else(|| CoreError::Validation("Không tìm thấy preset đang chọn.".to_string()))?;

        // Ensure Custom mode is active first.
        let _ = set_power_mode(LenovoPowerMode::Custom);

        let mut script_lines = vec![
            "$ErrorActionPreference = 'Stop'".to_string(),
            "$om = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_OTHER_METHOD".to_string(),
        ];
        for (name, &val) in &active.values {
            if let Some(cap_id) = cap_id_from_name(name) {
                let raw_id = cap_id & 0xFFFF_00FF;
                script_lines.push(format!(
                    "try {{ Invoke-CimMethod -InputObject $om -MethodName SetFeatureValue -Arguments @{{IDs=[uint32]{raw_id};value={val}}} | Out-Null }} catch {{}}"
                ));
            }
        }

        let ffs_val = if active.fan_full_speed { 1 } else { 0 };
        script_lines.push(format!(
            "try {{ Invoke-CimMethod -InputObject $om -MethodName SetFeatureValue -Arguments @{{IDs=[uint32]{CAP_FAN_FULL_SPEED};value={ffs_val}}} | Out-Null }} catch {{}}"
        ));

        if !active.fan_full_speed && active.fan_levels.len() == 10 {
            let mut arr = [1u16; 10];
            for (i, v) in active.fan_levels.iter().enumerate() {
                arr[i] = *v;
            }
            validate_fan_table(&arr, true)?;
            let bytes = encode_fan_table_bytes(&arr);
            let csv = bytes
                .iter()
                .map(|b| b.to_string())
                .collect::<Vec<_>>()
                .join(",");
            script_lines.push(format!(
                "$fm = Get-CimInstance -Namespace root/WMI -ClassName LENOVO_FAN_METHOD; \
                 if ($fm) {{ [byte[]]$ft = @({csv}); Invoke-CimMethod -InputObject $fm -MethodName Fan_Set_Table -Arguments @{{FanTable=$ft}} | Out-Null }}"
            ));
        }

        let out = run_ps(&script_lines.join("; "))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(CoreError::System(format!(
                "Áp dụng Chế độ Tùy chỉnh thất bại: {err}"
            )));
        }
    }

    Ok(get_lenovo_custom_mode_state())
}

pub fn delete_lenovo_custom_preset(preset_id: &str) -> Result<LenovoCustomModeState, CoreError> {
    if let Some(mut stored) = load_stored_presets() {
        if stored.presets.len() <= 1 {
            return Err(CoreError::Validation(
                "Phải giữ lại ít nhất 1 preset.".to_string(),
            ));
        }
        stored.presets.retain(|p| p.id != preset_id);
        if !stored.presets.iter().any(|p| p.id == stored.active_preset_id) {
            if let Some(first) = stored.presets.first() {
                stored.active_preset_id = first.id.clone();
            }
        }
        save_stored_presets(&stored)?;
    }
    Ok(get_lenovo_custom_mode_state())
}
