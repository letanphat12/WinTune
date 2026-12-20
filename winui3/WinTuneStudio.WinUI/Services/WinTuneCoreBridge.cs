using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.Json;
using System.Threading.Tasks;
using WinTuneStudio.WinUI.Models;

namespace WinTuneStudio.WinUI.Services;

public sealed class WinTuneCoreException : Exception
{
    public WinTuneCoreException(string message) : base(message) { }
}

public sealed class WinTuneCoreBridge
{
    private const string DllName = "wintune_core.dll";

    private static readonly Lazy<WinTuneCoreBridge> _instance =
        new(() => new WinTuneCoreBridge());

    private static readonly JsonSerializerOptions JsonOptions = new()
    {
        PropertyNameCaseInsensitive = true
    };

    public static WinTuneCoreBridge Instance => _instance.Value;

    private WinTuneCoreBridge() { }

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr wintune_init();

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern IntPtr wintune_invoke(byte[] cmdUtf8, byte[] argsUtf8);

    [DllImport(DllName, CallingConvention = CallingConvention.Cdecl)]
    private static extern void wintune_free_string(IntPtr ptr);

    private static byte[] ToNullTerminatedUtf8(string value)
    {
        int byteCount = Encoding.UTF8.GetByteCount(value);
        byte[] buffer = new byte[byteCount + 1];
        Encoding.UTF8.GetBytes(value, 0, value.Length, buffer, 0);
        buffer[byteCount] = 0;
        return buffer;
    }

    private static T DecodeEnvelope<T>(IntPtr ptr)
    {
        if (ptr == IntPtr.Zero)
        {
            throw new WinTuneCoreException("wintune_core.dll trả về con trỏ rỗng.");
        }

        string json;
        try
        {
            json = Marshal.PtrToStringUTF8(ptr)
                ?? throw new WinTuneCoreException("Không thể đọc chuỗi UTF-8 từ wintune_core.dll.");
        }
        finally
        {
            wintune_free_string(ptr);
        }

        FfiEnvelope<T>? envelope = JsonSerializer.Deserialize<FfiEnvelope<T>>(json, JsonOptions);
        if (envelope is null)
        {
            throw new WinTuneCoreException("Phản hồi JSON từ lõi Rust không hợp lệ.");
        }

        if (!envelope.Ok)
        {
            throw new WinTuneCoreException(string.IsNullOrWhiteSpace(envelope.Error)
                ? "Lệnh backend thất bại không rõ nguyên nhân."
                : envelope.Error);
        }

        if (envelope.Data is null)
        {
            throw new WinTuneCoreException("Dữ liệu trả về từ lõi Rust bị trống.");
        }

        return envelope.Data;
    }

    public Task<InitResult> InitializeAsync() =>
        Task.Run(() => DecodeEnvelope<InitResult>(wintune_init()));

    private Task<T> InvokeAsync<T>(string command, object? args = null)
    {
        return Task.Run(() =>
        {
            string argsJson = args is null ? "{}" : JsonSerializer.Serialize(args, JsonOptions);
            byte[] cmdBytes = ToNullTerminatedUtf8(command);
            byte[] argsBytes = ToNullTerminatedUtf8(argsJson);
            IntPtr resultPtr = wintune_invoke(cmdBytes, argsBytes);
            return DecodeEnvelope<T>(resultPtr);
        });
    }

    // --- 28 Typed Backend Commands ---

    public Task<UacStatus> GetUacStatusAsync() =>
        InvokeAsync<UacStatus>("get_uac_status");

    public Task<RestartAdminResult> RestartAsAdminAsync() =>
        InvokeAsync<RestartAdminResult>("restart_as_admin");

    public Task<TelemetrySnapshot> GetTelemetrySnapshotAsync() =>
        InvokeAsync<TelemetrySnapshot>("get_telemetry_snapshot");

    public Task<QuickHealthResponse> RunQuickHealthScanAsync() =>
        InvokeAsync<QuickHealthResponse>("run_quick_health_scan");

    public Task<List<ProcessMemInfo>> GetTopProcessesAsync(int limit = 20, bool includeProtected = false) =>
        InvokeAsync<List<ProcessMemInfo>>("get_top_processes", new { limit, include_protected = includeProtected });

    public Task<MemoryCleanResult> OptimizeMemoryNowAsync(bool purgeStandby) =>
        InvokeAsync<MemoryCleanResult>("optimize_memory_now", new { purge_standby = purgeStandby });

    public Task<AutoCleanConfig> GetAutoCleanConfigAsync() =>
        InvokeAsync<AutoCleanConfig>("get_auto_clean_config");

    public Task<AutoCleanConfig> UpdateAutoCleanConfigAsync(AutoCleanConfig config) =>
        InvokeAsync<AutoCleanConfig>("update_auto_clean_config", new { config });

    public Task<List<StartupItem>> ListStartupItemsAsync() =>
        InvokeAsync<List<StartupItem>>("list_startup_items");

    public Task<ActionRecord> ToggleStartupItemAsync(string id, bool enabled, bool createRestorePoint) =>
        InvokeAsync<ActionRecord>("toggle_startup_item", new { id, enabled, create_restore_point = createRestorePoint });

    public Task<List<ServiceItem>> ListServicesAsync() =>
        InvokeAsync<List<ServiceItem>>("list_services");

    public Task<ActionRecord> SetServiceModeAsync(string name, string mode, bool createRestorePoint) =>
        InvokeAsync<ActionRecord>("set_service_mode", new { name, mode, create_restore_point = createRestorePoint });

    public Task<List<JunkScanItem>> ScanJunkCategoriesAsync() =>
        InvokeAsync<List<JunkScanItem>>("scan_junk_categories");

    public Task<CleanReport> CleanJunkCategoriesAsync(List<JunkScanItem> items, List<string> selected) =>
        InvokeAsync<CleanReport>("clean_junk_categories", new { items, selected });

    public Task<CancelResult> CancelCurrentOperationAsync() =>
        InvokeAsync<CancelResult>("cancel_current_operation");

    public Task<List<PowerPlanInfo>> ListPowerPlansAsync() =>
        InvokeAsync<List<PowerPlanInfo>>("list_power_plans");

    public Task<ActionRecord> SetPowerPlanAsync(string guid) =>
        InvokeAsync<ActionRecord>("set_power_plan", new { guid });

    public Task<List<TweakItem>> ListTweaksAsync() =>
        InvokeAsync<List<TweakItem>>("list_tweaks");

    public Task<ActionRecord> ApplySingleTweakAsync(string id, bool enable, bool createRestorePoint) =>
        InvokeAsync<ActionRecord>("apply_single_tweak", new { id, enable, create_restore_point = createRestorePoint });

    public Task<PresetApplyResponse> ApplyTweakPresetAsync(string preset, bool createRestorePoint) =>
        InvokeAsync<PresetApplyResponse>("apply_tweak_preset", new { preset, create_restore_point = createRestorePoint });

    public Task<List<AppGpuPreference>> ListAppGpuPreferencesAsync() =>
        InvokeAsync<List<AppGpuPreference>>("list_app_gpu_preferences");

    public Task<ActionRecord> SetAppGpuPreferenceAsync(string exePath, string preference) =>
        InvokeAsync<ActionRecord>("set_app_gpu_preference", new { exe_path = exePath, preference });

    public Task<ActionRecord> RemoveAppGpuPreferenceAsync(string exePath) =>
        InvokeAsync<ActionRecord>("remove_app_gpu_preference", new { exe_path = exePath });

    public Task<List<SessionRecord>> ListAuditSessionsAsync() =>
        InvokeAsync<List<SessionRecord>>("list_audit_sessions");

    public Task<RestorePointResult> CreateManualRestorePointAsync(string description) =>
        InvokeAsync<RestorePointResult>("create_manual_restore_point", new { description });

    public Task<RollbackReport> RollbackActionAsync(string actionId) =>
        InvokeAsync<RollbackReport>("rollback_action", new { action_id = actionId });

    public Task<RollbackReport> RollbackSessionAsync(string sessionId) =>
        InvokeAsync<RollbackReport>("rollback_session", new { session_id = sessionId });

    public Task<AppPathsDto> GetAppPathsAsync() =>
        InvokeAsync<AppPathsDto>("get_app_paths");

    // --- v1.1 Backend Commands ---

    public Task<List<AppxPackageItem>> ListAppxPackagesAsync() =>
        InvokeAsync<List<AppxPackageItem>>("list_appx_packages");

    public Task<ActionRecord> RemoveAppxPackageAsync(string packageFullName, string name, bool createRestorePoint) =>
        InvokeAsync<ActionRecord>("remove_appx_package", new
        {
            package_full_name = packageFullName,
            name,
            create_restore_point = createRestorePoint
        });

    public Task<List<ScheduledTaskItem>> ListScheduledTasksAsync() =>
        InvokeAsync<List<ScheduledTaskItem>>("list_scheduled_tasks");

    public Task<ActionRecord> ToggleScheduledTaskAsync(string taskPath, string taskName, bool enabled, bool createRestorePoint) =>
        InvokeAsync<ActionRecord>("toggle_scheduled_task", new
        {
            task_path = taskPath,
            task_name = taskName,
            enabled,
            create_restore_point = createRestorePoint
        });

    public Task<SystemSpecs> GetSystemSpecsAsync() =>
        InvokeAsync<SystemSpecs>("get_system_specs");

    public Task<DisplayRefreshInfo> GetDisplayRefreshInfoAsync() =>
        InvokeAsync<DisplayRefreshInfo>("get_display_refresh_info");

    public Task<DisplayRefreshInfo> SetDisplayRefreshRateAsync(uint hz) =>
        InvokeAsync<DisplayRefreshInfo>("set_display_refresh_rate", new { hz });

    public Task<OemHardwareStatus> GetOemHardwareStatusAsync() =>
        InvokeAsync<OemHardwareStatus>("get_oem_hardware_status");

    public Task<string> LenovoSetBatteryModeAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_battery_mode", new { mode });

    public Task<string> LenovoSetThermalModeAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_thermal_mode", new { mode });

    public Task<bool> LenovoSetOverdriveAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_overdrive", new { enabled });

    public Task<uint> AsusSetBatteryLimitAsync(uint limit) =>
        InvokeAsync<uint>("asus_set_battery_limit", new { limit });

    public Task<string> AsusSetPerformanceModeAsync(string mode) =>
        InvokeAsync<string>("asus_set_performance_mode", new { mode });

    public Task<bool> AsusSetGpuEcoAsync(bool enabled) =>
        InvokeAsync<bool>("asus_set_gpu_eco", new { enabled });

    public Task<bool> AsusSetOverdriveAsync(bool enabled) =>
        InvokeAsync<bool>("asus_set_overdrive", new { enabled });

    public Task<string> InstallOemToolWingetAsync(string wingetId) =>
        InvokeAsync<string>("install_oem_tool_winget", new { winget_id = wingetId });

    // --- Lenovo Legion / LOQ Full Native Commands ---

    public Task<LenovoFullStatus> GetLenovoFullStatusAsync() =>
        InvokeAsync<LenovoFullStatus>("get_lenovo_full_status");

    public Task<string> LenovoSetPowerModeAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_power_mode", new { mode });

    public Task<bool> LenovoSetBatteryNightChargeAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_battery_night_charge", new { enabled });

    public Task<string> LenovoSetAlwaysOnUsbAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_always_on_usb", new { mode });

    public Task<string> LenovoSetInstantBootAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_instant_boot", new { mode });

    public Task<bool> LenovoSetFlipToBootAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_flip_to_boot", new { enabled });

    public Task<string> LenovoSetHybridModeAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_hybrid_mode", new { mode });

    public Task<string> LenovoSetKeyboardBacklightAsync(string mode) =>
        InvokeAsync<string>("lenovo_set_keyboard_backlight", new { mode });

    public Task<bool> LenovoSetPanelLogoAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_panel_logo", new { enabled });

    public Task<bool> LenovoSetTouchpadLockAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_touchpad_lock", new { enabled });

    public Task<bool> LenovoSetFnLockAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_fn_lock", new { enabled });

    public Task<bool> LenovoSetWinKeyLockAsync(bool enabled) =>
        InvokeAsync<bool>("lenovo_set_win_key_lock", new { enabled });

    public Task<object> TurnOffMonitorsAsync() =>
        InvokeAsync<object>("turn_off_monitors");

    public Task<bool> SetMicrophoneMutedAsync(bool muted) =>
        InvokeAsync<bool>("set_microphone_muted", new { muted });

    public Task<string> DgpuRestartAsync() =>
        InvokeAsync<string>("dgpu_restart");

    public Task<uint> DgpuKillAppsAsync() =>
        InvokeAsync<uint>("dgpu_kill_apps");

    public Task<GpuOcStatusDto> LenovoSetGpuOcAsync(bool enabled, int coreDeltaMhz, int memoryDeltaMhz) =>
        InvokeAsync<GpuOcStatusDto>("lenovo_set_gpu_oc", new
        {
            enabled,
            core_delta_mhz = coreDeltaMhz,
            memory_delta_mhz = memoryDeltaMhz
        });

    public Task<LenovoCustomModeState> GetLenovoCustomModeAsync() =>
        InvokeAsync<LenovoCustomModeState>("get_lenovo_custom_mode");

    public Task<LenovoCustomModeState> SaveApplyLenovoCustomModeAsync(LenovoCustomModeSavePayload state, bool applyNow) =>
        InvokeAsync<LenovoCustomModeState>("save_apply_lenovo_custom_mode", new { state, apply_now = applyNow });

    public Task<LenovoCustomModeState> LenovoDeleteCustomPresetAsync(string presetId) =>
        InvokeAsync<LenovoCustomModeState>("lenovo_delete_custom_preset", new { preset_id = presetId });
}
