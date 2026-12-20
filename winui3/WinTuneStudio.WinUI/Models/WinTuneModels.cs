using System.Collections.Generic;
using System.Text.Json;
using System.Text.Json.Serialization;

namespace WinTuneStudio.WinUI.Models;

public sealed class FfiEnvelope<T>
{
    [JsonPropertyName("ok")]
    public bool Ok { get; set; }

    [JsonPropertyName("data")]
    public T? Data { get; set; }

    [JsonPropertyName("error")]
    public string? Error { get; set; }
}

public sealed class InitResult
{
    [JsonPropertyName("initialized")]
    public bool Initialized { get; set; }

    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("paths")]
    public AppPathsDto? Paths { get; set; }
}

public sealed class UacStatus
{
    [JsonPropertyName("isAdmin")]
    public bool IsAdmin { get; set; }

    [JsonPropertyName("canElevate")]
    public bool CanElevate { get; set; }

    [JsonPropertyName("modeLabel")]
    public string ModeLabel { get; set; } = string.Empty;
}

public sealed class RestartAdminResult
{
    [JsonPropertyName("launched")]
    public bool Launched { get; set; }
}

public sealed class CancelResult
{
    [JsonPropertyName("cancelled")]
    public bool Cancelled { get; set; }
}

public sealed class TelemetrySnapshot
{
    [JsonPropertyName("timestamp_ms")]
    public ulong TimestampMs { get; set; }

    [JsonPropertyName("ram_total_mb")]
    public ulong RamTotalMb { get; set; }

    [JsonPropertyName("ram_in_use_mb")]
    public ulong RamInUseMb { get; set; }

    [JsonPropertyName("ram_standby_mb")]
    public ulong RamStandbyMb { get; set; }

    [JsonPropertyName("ram_modified_mb")]
    public ulong RamModifiedMb { get; set; }

    [JsonPropertyName("ram_available_mb")]
    public ulong RamAvailableMb { get; set; }

    [JsonPropertyName("cpu_usage_pct")]
    public double CpuUsagePct { get; set; }

    [JsonPropertyName("cpu_freq_mhz")]
    public uint CpuFreqMhz { get; set; }

    [JsonPropertyName("disk_read_kbps")]
    public ulong DiskReadKbps { get; set; }

    [JsonPropertyName("disk_write_kbps")]
    public ulong DiskWriteKbps { get; set; }

    [JsonPropertyName("system_drive_free_gb")]
    public double SystemDriveFreeGb { get; set; }

    [JsonPropertyName("process_count")]
    public uint ProcessCount { get; set; }

    [JsonPropertyName("battery_percent")]
    public double? BatteryPercent { get; set; }

    [JsonPropertyName("is_charging")]
    public bool? IsCharging { get; set; }

    [JsonPropertyName("power_plan_name")]
    public string PowerPlanName { get; set; } = string.Empty;
}

public sealed class QuickHealthReport
{
    [JsonPropertyName("score")]
    public int Score { get; set; }

    [JsonPropertyName("grade")]
    public string Grade { get; set; } = string.Empty;

    [JsonPropertyName("issues")]
    public List<string> Issues { get; set; } = new();

    [JsonPropertyName("recommendations")]
    public List<string> Recommendations { get; set; } = new();
}

public sealed class QuickHealthResponse
{
    [JsonPropertyName("report")]
    public QuickHealthReport Report { get; set; } = new();

    [JsonPropertyName("telemetry")]
    public TelemetrySnapshot Telemetry { get; set; } = new();

    [JsonPropertyName("junk_bytes")]
    public ulong JunkBytes { get; set; }

    [JsonPropertyName("enabled_startup_count")]
    public int EnabledStartupCount { get; set; }
}

public sealed class ProcessMemInfo
{
    [JsonPropertyName("pid")]
    public uint Pid { get; set; }

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("memory_mb")]
    public ulong MemoryMb { get; set; }

    [JsonPropertyName("is_protected")]
    public bool IsProtected { get; set; }
}

public sealed class AutoCleanConfig
{
    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    [JsonPropertyName("threshold_free_pct")]
    public float ThresholdFreePct { get; set; }

    [JsonPropertyName("threshold_free_mb")]
    public ulong ThresholdFreeMb { get; set; }

    [JsonPropertyName("cooldown_secs")]
    public ulong CooldownSecs { get; set; }
}

public sealed class MemoryCleanResult
{
    [JsonPropertyName("before_available_mb")]
    public ulong BeforeAvailableMb { get; set; }

    [JsonPropertyName("after_available_mb")]
    public ulong AfterAvailableMb { get; set; }

    [JsonPropertyName("freed_mb")]
    public long FreedMb { get; set; }

    [JsonPropertyName("trimmed_processes")]
    public uint TrimmedProcesses { get; set; }

    [JsonPropertyName("skipped_protected")]
    public uint SkippedProtected { get; set; }

    [JsonPropertyName("standby_purged")]
    public bool StandbyPurged { get; set; }

    [JsonPropertyName("warnings")]
    public List<string> Warnings { get; set; } = new();
}

public sealed class StartupItem
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("command")]
    public string Command { get; set; } = string.Empty;

    [JsonPropertyName("location")]
    public string Location { get; set; } = string.Empty;

    [JsonPropertyName("source")]
    public string Source { get; set; } = string.Empty;

    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("impact_note")]
    public string ImpactNote { get; set; } = string.Empty;
}

public sealed class ServiceItem
{
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("display_name")]
    public string DisplayName { get; set; } = string.Empty;

    [JsonPropertyName("status")]
    public string Status { get; set; } = string.Empty;

    [JsonPropertyName("start_mode")]
    public string StartMode { get; set; } = string.Empty;

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("protected")]
    public bool Protected { get; set; }

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;
}

public sealed class JunkScanItem
{
    [JsonPropertyName("category")]
    public string Category { get; set; } = string.Empty;

    [JsonPropertyName("label")]
    public string Label { get; set; } = string.Empty;

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("file_count")]
    public ulong FileCount { get; set; }

    [JsonPropertyName("total_bytes")]
    public ulong TotalBytes { get; set; }

    [JsonPropertyName("requires_admin")]
    public bool RequiresAdmin { get; set; }

    [JsonPropertyName("browser_running_warning")]
    public string? BrowserRunningWarning { get; set; }

    [JsonPropertyName("sample_paths")]
    public List<string> SamplePaths { get; set; } = new();

    [JsonPropertyName("target_roots")]
    public List<string> TargetRoots { get; set; } = new();
}

public sealed class CleanReport
{
    [JsonPropertyName("deleted_files")]
    public ulong DeletedFiles { get; set; }

    [JsonPropertyName("freed_bytes")]
    public ulong FreedBytes { get; set; }

    [JsonPropertyName("skipped_locked")]
    public ulong SkippedLocked { get; set; }

    [JsonPropertyName("errors")]
    public List<string> Errors { get; set; } = new();

    [JsonPropertyName("cancelled")]
    public bool Cancelled { get; set; }
}

public sealed class PowerPlanInfo
{
    [JsonPropertyName("guid")]
    public string Guid { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("is_active")]
    public bool IsActive { get; set; }
}

public sealed class TweakItem
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("category")]
    public string Category { get; set; } = "Performance";

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("registry_key")]
    public string RegistryKey { get; set; } = string.Empty;

    [JsonPropertyName("value_name")]
    public string ValueName { get; set; } = string.Empty;

    [JsonPropertyName("requires_admin")]
    public bool RequiresAdmin { get; set; }

    [JsonPropertyName("requires_reboot")]
    public bool RequiresReboot { get; set; }

    [JsonPropertyName("applied")]
    public bool Applied { get; set; }
}

public sealed class AppGpuPreference
{
    [JsonPropertyName("exe_path")]
    public string ExePath { get; set; } = string.Empty;

    [JsonPropertyName("preference")]
    public string Preference { get; set; } = "SystemDefault";
}

public sealed class OperationSummary
{
    [JsonPropertyName("operation_id")]
    public string OperationId { get; set; } = string.Empty;

    [JsonPropertyName("module")]
    public string Module { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("started_at")]
    public string StartedAt { get; set; } = string.Empty;

    [JsonPropertyName("finished_at")]
    public string? FinishedAt { get; set; }

    [JsonPropertyName("succeeded")]
    public int Succeeded { get; set; }

    [JsonPropertyName("failed")]
    public int Failed { get; set; }

    [JsonPropertyName("skipped")]
    public int Skipped { get; set; }

    [JsonPropertyName("cancelled")]
    public bool Cancelled { get; set; }

    [JsonPropertyName("messages")]
    public List<string> Messages { get; set; } = new();
}

public sealed class ActionRecord
{
    [JsonPropertyName("action_id")]
    public string ActionId { get; set; } = string.Empty;

    [JsonPropertyName("created_at")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("module")]
    public string Module { get; set; } = string.Empty;

    [JsonPropertyName("target")]
    public string Target { get; set; } = string.Empty;

    [JsonPropertyName("action_type")]
    public string ActionType { get; set; } = string.Empty;

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("before_value")]
    public JsonElement? BeforeValue { get; set; }

    [JsonPropertyName("after_value")]
    public JsonElement? AfterValue { get; set; }

    [JsonPropertyName("reg_backup_path")]
    public string? RegBackupPath { get; set; }

    [JsonPropertyName("rolled_back")]
    public bool RolledBack { get; set; }

    [JsonPropertyName("rolled_back_at")]
    public string? RolledBackAt { get; set; }
}

public sealed class SessionRecord
{
    [JsonPropertyName("session_id")]
    public string SessionId { get; set; } = string.Empty;

    [JsonPropertyName("created_at")]
    public string CreatedAt { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("restore_point_created")]
    public bool RestorePointCreated { get; set; }

    [JsonPropertyName("restore_point_warning")]
    public string? RestorePointWarning { get; set; }

    [JsonPropertyName("actions")]
    public List<ActionRecord> Actions { get; set; } = new();
}

public sealed class PresetApplyResponse
{
    [JsonPropertyName("session")]
    public SessionRecord Session { get; set; } = new();

    [JsonPropertyName("summary")]
    public OperationSummary Summary { get; set; } = new();
}

public sealed class RestorePointResult
{
    [JsonPropertyName("created")]
    public bool Created { get; set; }

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("warning")]
    public string? Warning { get; set; }

    [JsonPropertyName("remediation")]
    public string? Remediation { get; set; }
}

public sealed class RollbackItemFailure
{
    [JsonPropertyName("action_id")]
    public string ActionId { get; set; } = string.Empty;

    [JsonPropertyName("target")]
    public string Target { get; set; } = string.Empty;

    [JsonPropertyName("error")]
    public string Error { get; set; } = string.Empty;
}

public sealed class RollbackReport
{
    [JsonPropertyName("session_id")]
    public string? SessionId { get; set; }

    [JsonPropertyName("total_attempted")]
    public int TotalAttempted { get; set; }

    [JsonPropertyName("succeeded")]
    public int Succeeded { get; set; }

    [JsonPropertyName("failed")]
    public List<RollbackItemFailure> Failed { get; set; } = new();
}

public sealed class AppPathsDto
{
    [JsonPropertyName("root")]
    public string Root { get; set; } = string.Empty;

    [JsonPropertyName("logs_dir")]
    public string LogsDir { get; set; } = string.Empty;

    [JsonPropertyName("backups_dir")]
    public string BackupsDir { get; set; } = string.Empty;

    [JsonPropertyName("audit_ledger_path")]
    public string AuditLedgerPath { get; set; } = string.Empty;
}

// --- v1.1 DTOs ---

public sealed class AppxPackageItem
{
    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("package_full_name")]
    public string PackageFullName { get; set; } = string.Empty;

    [JsonPropertyName("display_name")]
    public string DisplayName { get; set; } = string.Empty;

    [JsonPropertyName("version")]
    public string Version { get; set; } = string.Empty;

    [JsonPropertyName("publisher")]
    public string Publisher { get; set; } = string.Empty;

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Moderate";

    [JsonPropertyName("is_protected")]
    public bool IsProtected { get; set; }

    [JsonPropertyName("is_curated_bloat")]
    public bool IsCuratedBloat { get; set; }

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;
}

public sealed class ScheduledTaskItem
{
    [JsonPropertyName("id")]
    public string Id { get; set; } = string.Empty;

    [JsonPropertyName("task_path")]
    public string TaskPath { get; set; } = string.Empty;

    [JsonPropertyName("task_name")]
    public string TaskName { get; set; } = string.Empty;

    [JsonPropertyName("display_name")]
    public string DisplayName { get; set; } = string.Empty;

    [JsonPropertyName("state")]
    public string State { get; set; } = string.Empty;

    [JsonPropertyName("enabled")]
    public bool Enabled { get; set; }

    [JsonPropertyName("risk_level")]
    public string RiskLevel { get; set; } = "Safe";

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;
}

public sealed class SystemSpecs
{
    [JsonPropertyName("manufacturer")]
    public string Manufacturer { get; set; } = string.Empty;

    [JsonPropertyName("model")]
    public string Model { get; set; } = string.Empty;

    [JsonPropertyName("bios_version")]
    public string BiosVersion { get; set; } = string.Empty;

    [JsonPropertyName("os_name")]
    public string OsName { get; set; } = string.Empty;

    [JsonPropertyName("os_build")]
    public string OsBuild { get; set; } = string.Empty;

    [JsonPropertyName("cpu_name")]
    public string CpuName { get; set; } = string.Empty;

    [JsonPropertyName("gpu_names")]
    public List<string> GpuNames { get; set; } = new();

    [JsonPropertyName("total_ram_gb")]
    public double TotalRamGb { get; set; }

    [JsonPropertyName("detected_oem")]
    public string DetectedOem { get; set; } = "Other";
}

public sealed class DisplayRefreshInfo
{
    [JsonPropertyName("width")]
    public uint Width { get; set; }

    [JsonPropertyName("height")]
    public uint Height { get; set; }

    [JsonPropertyName("current_hz")]
    public uint CurrentHz { get; set; }

    [JsonPropertyName("supported_hz")]
    public List<uint> SupportedHz { get; set; } = new();
}

public sealed class LenovoStatus
{
    [JsonPropertyName("battery_supported")]
    public bool BatterySupported { get; set; }

    [JsonPropertyName("battery_mode")]
    public string? BatteryMode { get; set; }

    [JsonPropertyName("gamezone_supported")]
    public bool GamezoneSupported { get; set; }

    [JsonPropertyName("thermal_mode")]
    public string? ThermalMode { get; set; }

    [JsonPropertyName("overdrive_supported")]
    public bool OverdriveSupported { get; set; }

    [JsonPropertyName("overdrive_enabled")]
    public bool? OverdriveEnabled { get; set; }

    [JsonPropertyName("message")]
    public string? Message { get; set; }
}

public sealed class AsusStatus
{
    [JsonPropertyName("acpi_supported")]
    public bool AcpiSupported { get; set; }

    [JsonPropertyName("battery_limit_supported")]
    public bool BatteryLimitSupported { get; set; }

    [JsonPropertyName("battery_limit_pct")]
    public uint? BatteryLimitPct { get; set; }

    [JsonPropertyName("performance_supported")]
    public bool PerformanceSupported { get; set; }

    [JsonPropertyName("performance_mode")]
    public string? PerformanceMode { get; set; }

    [JsonPropertyName("gpu_eco_supported")]
    public bool GpuEcoSupported { get; set; }

    [JsonPropertyName("gpu_eco_enabled")]
    public bool? GpuEcoEnabled { get; set; }

    [JsonPropertyName("overdrive_supported")]
    public bool OverdriveSupported { get; set; }

    [JsonPropertyName("overdrive_enabled")]
    public bool? OverdriveEnabled { get; set; }

    [JsonPropertyName("message")]
    public string? Message { get; set; }
}

public sealed class OemToolEntry
{
    [JsonPropertyName("winget_id")]
    public string WingetId { get; set; } = string.Empty;

    [JsonPropertyName("name")]
    public string Name { get; set; } = string.Empty;

    [JsonPropertyName("oem")]
    public string Oem { get; set; } = "Other";

    [JsonPropertyName("description")]
    public string Description { get; set; } = string.Empty;

    [JsonPropertyName("url")]
    public string Url { get; set; } = string.Empty;
}

public sealed class OemHardwareStatus
{
    [JsonPropertyName("specs")]
    public SystemSpecs Specs { get; set; } = new();

    [JsonPropertyName("display")]
    public DisplayRefreshInfo? Display { get; set; }

    [JsonPropertyName("lenovo")]
    public LenovoStatus Lenovo { get; set; } = new();

    [JsonPropertyName("asus")]
    public AsusStatus Asus { get; set; } = new();

    [JsonPropertyName("recommended_tools")]
    public List<OemToolEntry> RecommendedTools { get; set; } = new();
}
