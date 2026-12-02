// Khớp 1-1 với các struct/enum Rust của `wintune_core` và `commands.rs`.

export type ModuleId =
  | "Dashboard"
  | "Memory"
  | "StartupServices"
  | "Cleaner"
  | "Tweaks"
  | "Safety";

export type RiskLevel = "Safe" | "Moderate" | "Advanced";

export interface UacStatus {
  is_admin: boolean;
  can_elevate: boolean;
  mode_label: string;
}

export interface TelemetrySnapshot {
  timestamp_ms: number;
  ram_total_mb: number;
  ram_in_use_mb: number;
  ram_standby_mb: number;
  ram_modified_mb: number;
  ram_available_mb: number;
  cpu_usage_pct: number;
  cpu_freq_mhz: number;
  disk_read_kbps: number;
  disk_write_kbps: number;
  system_drive_free_gb: number;
  process_count: number;
  battery_percent: number | null;
  is_charging: boolean | null;
  power_plan_name: string;
}

export type HealthGrade = "Excellent" | "Good" | "Fair" | "NeedsAttention";

export interface QuickHealthReport {
  score: number;
  grade: HealthGrade;
  issues: string[];
  recommendations: string[];
}

export interface QuickHealthResponse {
  report: QuickHealthReport;
  telemetry: TelemetrySnapshot;
  junk_bytes: number;
  enabled_startup_count: number;
}

export interface ProcessMemInfo {
  pid: number;
  name: string;
  memory_mb: number;
  is_protected: boolean;
}

export interface AutoCleanConfig {
  enabled: boolean;
  threshold_free_pct: number;
  threshold_free_mb: number;
  cooldown_secs: number;
}

export interface MemoryCleanResult {
  before_available_mb: number;
  after_available_mb: number;
  freed_mb: number;
  trimmed_processes: number;
  skipped_protected: number;
  standby_purged: boolean;
  warnings: string[];
}

export type StartupSource =
  | "RegistryHkcu"
  | "RegistryHklm"
  | "StartupFolder"
  | "ScheduledTask";

export interface StartupItem {
  id: string;
  name: string;
  command: string;
  location: string;
  source: StartupSource;
  enabled: boolean;
  risk_level: RiskLevel;
  impact_note: string;
}

export type ServiceStartMode = "Automatic" | "Manual" | "Disabled" | "Unknown";

export type ServiceStatus = "Running" | "Stopped" | "Paused" | "Pending" | "Unknown";

export interface ServiceItem {
  name: string;
  display_name: string;
  status: ServiceStatus;
  start_mode: ServiceStartMode;
  risk_level: RiskLevel;
  protected: boolean;
  description: string;
}

export type JunkCategoryId =
  | "WindowsTemp"
  | "WindowsUpdateCache"
  | "DirectXShaderCache"
  | "BrowserCache"
  | "RecycleBin"
  | "CrashDumpsLogs";

export interface JunkScanItem {
  category: JunkCategoryId;
  label: string;
  description: string;
  risk_level: RiskLevel;
  file_count: number;
  total_bytes: number;
  requires_admin: boolean;
  browser_running_warning: string | null;
  sample_paths: string[];
  target_roots: string[];
}

export interface CleanReport {
  deleted_files: number;
  freed_bytes: number;
  skipped_locked: number;
  errors: string[];
  cancelled: boolean;
}

export interface PowerPlanInfo {
  guid: string;
  name: string;
  is_active: boolean;
}

export type TweakId =
  | "MenuShowDelay"
  | "DisableTransparency"
  | "ReduceAnimations"
  | "DisableBackgroundApps"
  | "DisableGameDvr"
  | "EnableHags"
  | "DisableNvidiaTelemetry";

export type GpuPreferenceMode = "SystemDefault" | "PowerSaving" | "HighPerformance";

export interface AppGpuPreference {
  exe_path: string;
  preference: GpuPreferenceMode;
}

export interface TweakItem {
  id: TweakId;
  name: string;
  description: string;
  risk_level: RiskLevel;
  registry_key: string;
  value_name: string;
  requires_admin: boolean;
  requires_reboot: boolean;
  applied: boolean;
}

export type TweakPreset = "OfficeSmooth" | "GamingHeavy" | "WindowsDefault";

export interface OperationSummary {
  operation_id: string;
  module: ModuleId;
  title: string;
  started_at: string;
  finished_at: string | null;
  succeeded: number;
  failed: number;
  skipped: number;
  cancelled: boolean;
  messages: string[];
}

export interface PresetApplyResponse {
  session: SessionRecord;
  summary: OperationSummary;
}

export type ActionType =
  | "RegistrySet"
  | "RegistryDelete"
  | "ServiceStartType"
  | "StartupToggle"
  | "PowerPlan"
  | "FileDelete"
  | "MemoryTrim"
  | "RestorePoint";

export interface ActionRecord {
  action_id: string;
  created_at: string;
  module: ModuleId;
  target: string;
  action_type: ActionType;
  risk_level: RiskLevel;
  description: string;
  before_value: unknown;
  after_value: unknown;
  reg_backup_path: string | null;
  rolled_back: boolean;
  rolled_back_at: string | null;
}

export interface SessionRecord {
  session_id: string;
  created_at: string;
  title: string;
  restore_point_created: boolean;
  restore_point_warning: string | null;
  actions: ActionRecord[];
}

export interface RestorePointResult {
  created: boolean;
  description: string;
  warning: string | null;
  remediation: string | null;
}

export interface RollbackItemFailure {
  action_id: string;
  target: string;
  error: string;
}

export interface RollbackReport {
  session_id: string | null;
  total_attempted: number;
  succeeded: number;
  failed: RollbackItemFailure[];
}

export interface AppPathsDto {
  root: string;
  logs_dir: string;
  backups_dir: string;
  audit_ledger_path: string;
}
