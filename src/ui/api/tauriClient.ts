import { invoke } from "@tauri-apps/api/core";
import type {
  ActionRecord,
  AppGpuPreference,
  AppPathsDto,
  AutoCleanConfig,
  CleanReport,
  GpuPreferenceMode,
  HealthGrade,
  JunkCategoryId,
  JunkScanItem,
  MemoryCleanResult,
  PowerPlanInfo,
  PresetApplyResponse,
  ProcessMemInfo,
  QuickHealthResponse,
  RestorePointResult,
  RollbackReport,
  ServiceItem,
  ServiceStartMode,
  SessionRecord,
  StartupItem,
  TelemetrySnapshot,
  TweakId,
  TweakItem,
  TweakPreset,
  UacStatus,
} from "../types";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

const MB = 1024 * 1024;
const GB = 1024 * MB;

type UndoKind = "startup" | "service" | "power_plan" | "tweak" | "gpu_pref";

interface UndoEntry {
  kind: UndoKind;
  target: string;
  before: unknown;
}

interface PreviewState {
  memInUseMb: number;
  memStandbyMb: number;
  memModifiedMb: number;
  autoClean: AutoCleanConfig;
  startup: StartupItem[];
  services: ServiceItem[];
  junk: JunkScanItem[];
  powerPlans: PowerPlanInfo[];
  tweaks: TweakItem[];
  gpuPreferences: AppGpuPreference[];
  sessions: SessionRecord[];
  undo: Map<string, UndoEntry>;
  restorePointSeq: number;
  cancelled: boolean;
}

const RAM_TOTAL_MB = 16384;

const PRESET_TWEAKS: Record<TweakPreset, readonly TweakId[]> = {
  OfficeSmooth: ["MenuShowDelay", "DisableTransparency", "DisableBackgroundApps"],
  GamingHeavy: [
    "MenuShowDelay",
    "DisableTransparency",
    "ReduceAnimations",
    "DisableGameDvr",
    "EnableHags",
  ],
  WindowsDefault: [
    "MenuShowDelay",
    "DisableTransparency",
    "ReduceAnimations",
    "DisableBackgroundApps",
    "DisableGameDvr",
    "EnableHags",
  ],
};

function createInitialState(): PreviewState {
  return {
    memInUseMb: 10840,
    memStandbyMb: 3120,
    memModifiedMb: 180,
    autoClean: {
      enabled: true,
      threshold_free_pct: 15,
      threshold_free_mb: 2048,
      cooldown_secs: 300,
    },
    startup: [
      {
        id: "hkcu-onedrive",
        name: "Microsoft OneDrive",
        command: '"C:\\Program Files\\Microsoft OneDrive\\OneDrive.exe" /background',
        location: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        source: "RegistryHkcu",
        enabled: true,
        risk_level: "Safe",
        impact_note: "Tốn thêm ~180 MB RAM nền khi vừa bật máy.",
      },
      {
        id: "hkcu-discord",
        name: "Discord",
        command: '"%LOCALAPPDATA%\\Discord\\Update.exe" --processStart Discord.exe',
        location: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        source: "RegistryHkcu",
        enabled: true,
        risk_level: "Safe",
        impact_note: "Khởi động chậm thêm ~1.8 giây; có thể mở thủ công khi cần.",
      },
      {
        id: "hklm-securityhealth",
        name: "Windows Security Systray",
        command: "%windir%\\system32\\SecurityHealthSystray.exe",
        location: "HKLM\\Software\\Microsoft\\Windows\\CurrentVersion\\Run",
        source: "RegistryHklm",
        enabled: true,
        risk_level: "Advanced",
        impact_note: "Hiển thị trạng thái bảo vệ Windows Defender trên khay hệ thống.",
      },
      {
        id: "folder-spotify",
        name: "Spotify",
        command: '"%APPDATA%\\Spotify\\Spotify.exe" --autostart --minimized',
        location: "Startup Folder",
        source: "StartupFolder",
        enabled: false,
        risk_level: "Safe",
        impact_note: "Đang tắt khỏi danh sách khởi động tự động.",
      },
      {
        id: "task-adobeupdater",
        name: "Adobe Acrobat Update Task",
        command: '"C:\\Program Files (x86)\\Common Files\\Adobe\\ARM\\1.0\\AdobeARM.exe"',
        location: "\\Adobe Acrobat Update Task",
        source: "ScheduledTask",
        enabled: true,
        risk_level: "Moderate",
        impact_note: "Tác vụ kiểm tra cập nhật định kỳ trong nền.",
      },
    ],
    services: [
      {
        name: "DiagTrack",
        display_name: "Connected User Experiences and Telemetry",
        status: "Running",
        start_mode: "Automatic",
        risk_level: "Safe",
        protected: false,
        description: "Thu thập & gửi dữ liệu chẩn đoán (telemetry) về Microsoft. Tắt giúp giảm tác vụ nền và I/O.",
      },
      {
        name: "SysMain",
        display_name: "SysMain (Superfetch)",
        status: "Running",
        start_mode: "Automatic",
        risk_level: "Moderate",
        protected: false,
        description: "Nạp trước ứng dụng vào RAM. Tắt có thể giảm I/O nhưng mở app lớn lần đầu chậm hơn nhẹ.",
      },
      {
        name: "Spooler",
        display_name: "Print Spooler",
        status: "Running",
        start_mode: "Automatic",
        risk_level: "Moderate",
        protected: false,
        description: "Hàng đợi in. Chỉ tắt nếu laptop không in và không xuất máy in PDF.",
      },
      {
        name: "Fax",
        display_name: "Fax Service",
        status: "Stopped",
        start_mode: "Manual",
        risk_level: "Safe",
        protected: false,
        description: "Gửi/nhận fax. Không cần thiết trên laptop cá nhân.",
      },
      {
        name: "WinDefend",
        display_name: "Microsoft Defender Antivirus Service",
        status: "Running",
        start_mode: "Automatic",
        risk_level: "Advanced",
        protected: true,
        description: "Lõi bảo vệ thời gian thực của Windows (Được bảo vệ cứng, không cho phép tắt).",
      },
    ],
    junk: [
      {
        category: "WindowsTemp",
        label: "Tệp tạm Windows",
        description: "Tệp tạm của người dùng (%TEMP%) và hệ thống (C:\\Windows\\Temp), an toàn để xóa.",
        risk_level: "Safe",
        file_count: 4821,
        total_bytes: Math.round(1.38 * GB),
        requires_admin: false,
        browser_running_warning: null,
        sample_paths: ["C:\\Users\\Demo\\AppData\\Local\\Temp\\aria-debug-912.log"],
        target_roots: ["C:\\Users\\Demo\\AppData\\Local\\Temp"],
      },
      {
        category: "WindowsUpdateCache",
        label: "Bộ nhớ đệm Windows Update",
        description: "Gói cập nhật đã tải về (SoftwareDistribution\\Download); Windows sẽ tải lại nếu cần.",
        risk_level: "Moderate",
        file_count: 312,
        total_bytes: Math.round(2.14 * GB),
        requires_admin: true,
        browser_running_warning: null,
        sample_paths: ["C:\\Windows\\SoftwareDistribution\\Download\\cab_001.cab"],
        target_roots: ["C:\\Windows\\SoftwareDistribution\\Download"],
      },
      {
        category: "DirectXShaderCache",
        label: "Bộ nhớ đệm DirectX Shader",
        description: "Shader đã biên dịch; sẽ được tạo lại tự động khi mở game hoặc phần mềm đồ họa.",
        risk_level: "Safe",
        file_count: 642,
        total_bytes: Math.round(415 * MB),
        requires_admin: false,
        browser_running_warning: null,
        sample_paths: ["C:\\Users\\Demo\\AppData\\Local\\D3DSCache\\shader_01.bin"],
        target_roots: ["C:\\Users\\Demo\\AppData\\Local\\D3DSCache"],
      },
      {
        category: "BrowserCache",
        label: "Bộ nhớ đệm trình duyệt",
        description: "Cache của Chrome, Edge, Firefox; không ảnh hưởng mật khẩu hay lịch sử.",
        risk_level: "Safe",
        file_count: 15342,
        total_bytes: Math.round(890 * MB),
        requires_admin: false,
        browser_running_warning:
          "Trình duyệt đang chạy: chrome.exe. Hãy đóng trình duyệt trước khi dọn để tránh tệp bị khóa.",
        sample_paths: ["C:\\Users\\Demo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache"],
        target_roots: ["C:\\Users\\Demo\\AppData\\Local\\Google\\Chrome\\User Data\\Default\\Cache"],
      },
      {
        category: "RecycleBin",
        label: "Thùng rác",
        description: "Các tệp đã xóa tạm đang nằm trong Thùng rác.",
        risk_level: "Moderate",
        file_count: 96,
        total_bytes: Math.round(1.12 * GB),
        requires_admin: false,
        browser_running_warning: null,
        sample_paths: ["C:\\$Recycle.Bin\\S-1-5-21\\$R9821.zip"],
        target_roots: ["C:\\$Recycle.Bin"],
      },
      {
        category: "CrashDumpsLogs",
        label: "Crash dump & nhật ký lỗi",
        description: "Bản ghi lỗi và crash dump cũ.",
        risk_level: "Safe",
        file_count: 18,
        total_bytes: Math.round(128 * MB),
        requires_admin: true,
        browser_running_warning: null,
        sample_paths: ["C:\\Users\\Demo\\AppData\\Local\\CrashDumps\\app.dmp"],
        target_roots: ["C:\\Users\\Demo\\AppData\\Local\\CrashDumps"],
      },
    ],
    powerPlans: [
      { guid: "381b4222-f694-41f0-9685-ff5bb260df2e", name: "Balanced", is_active: true },
      { guid: "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c", name: "High performance", is_active: false },
      { guid: "a1841308-3541-4fab-bc81-f71556f20b4a", name: "Power saver", is_active: false },
    ],
    tweaks: [
      {
        id: "MenuShowDelay",
        name: "Tăng tốc độ mở Menu",
        description: "Giảm độ trễ hiển thị menu ngữ cảnh từ 400ms xuống 80ms.",
        risk_level: "Safe",
        registry_key: "HKCU\\Control Panel\\Desktop",
        value_name: "MenuShowDelay",
        requires_admin: false,
        requires_reboot: false,
        applied: false,
      },
      {
        id: "DisableTransparency",
        name: "Tắt hiệu ứng trong suốt (Transparency)",
        description: "Giảm tải GPU tích hợp và tăng độ phản hồi cửa sổ Windows.",
        risk_level: "Safe",
        registry_key: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize",
        value_name: "EnableTransparency",
        requires_admin: false,
        requires_reboot: false,
        applied: false,
      },
      {
        id: "ReduceAnimations",
        name: "Giảm hiệu ứng hoạt ảnh thừa",
        description: "Chuyển VisualFXSetting sang chế độ ưu tiên hiệu năng (Best Performance).",
        risk_level: "Safe",
        registry_key: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\VisualEffects",
        value_name: "VisualFXSetting",
        requires_admin: false,
        requires_reboot: false,
        applied: false,
      },
      {
        id: "DisableBackgroundApps",
        name: "Tắt ứng dụng chạy nền không cần thiết",
        description: "Hạn chế app UWP chạy ngầm tiêu tốn RAM và pin laptop.",
        risk_level: "Safe",
        registry_key: "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\BackgroundAccessApplications",
        value_name: "GlobalUserDisabled",
        requires_admin: false,
        requires_reboot: false,
        applied: false,
      },
      {
        id: "DisableGameDvr",
        name: "Tắt Game DVR / Quay nền",
        description: "Tránh tụt FPS và giảm chiếm dụng bộ nhớ đệm video khi chơi game.",
        risk_level: "Moderate",
        registry_key: "HKCU\\System\\GameConfigStore",
        value_name: "GameDVR_Enabled",
        requires_admin: false,
        requires_reboot: false,
        applied: false,
      },
      {
        id: "EnableHags",
        name: "Bật Hardware-Accelerated GPU Scheduling (HAGS)",
        description: "Giảm độ trễ hàng đợi GPU (cần quyền Admin, driver hỗ trợ và khởi động lại).",
        risk_level: "Advanced",
        registry_key: "HKLM\\SYSTEM\\CurrentControlSet\\Control\\GraphicsDrivers",
        value_name: "HwSchMode",
        requires_admin: true,
        requires_reboot: true,
        applied: false,
      },
      {
        id: "DisableNvidiaTelemetry",
        name: "Tắt NVIDIA Telemetry",
        description: "Tắt gửi dữ liệu chẩn đoán NVIDIA Control Panel (chỉ áp dụng máy có GPU NVIDIA, cần quyền Admin).",
        risk_level: "Safe",
        registry_key: "HKLM\\SOFTWARE\\NVIDIA Corporation\\NvControlPanel2\\Client",
        value_name: "OptInOrOutPreference",
        requires_admin: true,
        requires_reboot: false,
        applied: false,
      },
    ],
    gpuPreferences: [
      {
        exe_path: "C:\\Games\\Valorant\\VALORANT.exe",
        preference: "HighPerformance",
      },
    ],
    sessions: [],
    undo: new Map<string, UndoEntry>(),
    restorePointSeq: 12,
    cancelled: false,
  };
}

let previewState: PreviewState | null = null;

function store(): PreviewState {
  if (previewState === null) previewState = createInitialState();
  return previewState;
}

function clone<T>(v: T): T {
  return structuredClone(v);
}

function delay(ms = 140): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function uid(): string {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return crypto.randomUUID();
  }
  return `id-${Date.now().toString(36)}-${Math.random().toString(36).slice(2, 8)}`;
}

function nowIso(): string {
  return new Date().toISOString();
}

function beginSession(title: string, restorePointCreated: boolean): SessionRecord {
  const s = store();
  if (restorePointCreated) s.restorePointSeq += 1;
  const session: SessionRecord = {
    session_id: uid(),
    created_at: nowIso(),
    title,
    restore_point_created: restorePointCreated,
    restore_point_warning: null,
    actions: [],
  };
  s.sessions.unshift(session);
  return session;
}

function recordAction(
  session: SessionRecord,
  kind: UndoKind,
  module: ActionRecord["module"],
  actionType: ActionRecord["action_type"],
  riskLevel: ActionRecord["risk_level"],
  target: string,
  description: string,
  beforeValue: unknown,
  afterValue: unknown,
  regBackupPath: string | null = null,
): ActionRecord {
  const action: ActionRecord = {
    action_id: uid(),
    created_at: nowIso(),
    module,
    target,
    action_type: actionType,
    risk_level: riskLevel,
    description,
    before_value: beforeValue,
    after_value: afterValue,
    reg_backup_path: regBackupPath,
    rolled_back: false,
    rolled_back_at: null,
  };
  session.actions.push(action);
  store().undo.set(action.action_id, { kind, target, before: beforeValue });
  return action;
}

function buildTelemetry(): TelemetrySnapshot {
  const s = store();
  const jitter = Math.round((Math.random() - 0.5) * 220);
  const inUse = Math.min(RAM_TOTAL_MB - 1500, Math.max(3200, s.memInUseMb + jitter));
  const available = Math.max(600, RAM_TOTAL_MB - inUse);
  const activePlan = s.powerPlans.find((p) => p.is_active)?.name ?? "Balanced";
  return {
    timestamp_ms: Date.now(),
    ram_total_mb: RAM_TOTAL_MB,
    ram_in_use_mb: inUse,
    ram_standby_mb: Math.min(s.memStandbyMb, available - 300),
    ram_modified_mb: s.memModifiedMb,
    ram_available_mb: available,
    cpu_usage_pct: Math.round((14 + Math.random() * 22) * 10) / 10,
    cpu_freq_mhz: Math.round(2800 + Math.random() * 1100),
    disk_read_kbps: Math.round(450 + Math.random() * 3200),
    disk_write_kbps: Math.round(210 + Math.random() * 1800),
    system_drive_free_gb: 118.4,
    process_count: 184,
    battery_percent: 82,
    is_charging: true,
    power_plan_name: activePlan,
  };
}

function applyStartup(id: string, enabled: boolean): StartupItem {
  const item = store().startup.find((x) => x.id === id);
  if (!item) throw new Error(`Không tìm thấy mục khởi động "${id}".`);
  item.enabled = enabled;
  return item;
}

function applyService(name: string, mode: ServiceStartMode): ServiceItem {
  const svc = store().services.find((x) => x.name.toLowerCase() === name.toLowerCase());
  if (!svc) throw new Error(`Không tìm thấy dịch vụ "${name}".`);
  if (svc.protected) {
    throw new Error(`Dịch vụ "${svc.name}" nằm trong danh sách bảo vệ, không được phép thay đổi.`);
  }
  svc.start_mode = mode;
  svc.status = mode === "Disabled" ? "Stopped" : "Running";
  return svc;
}

function applyPowerPlan(guid: string): PowerPlanInfo {
  const s = store();
  const plan = s.powerPlans.find((p) => p.guid === guid);
  if (!plan) throw new Error(`Không tìm thấy Power Plan "${guid}".`);
  for (const p of s.powerPlans) p.is_active = p.guid === guid;
  return plan;
}

function applyTweakState(id: TweakId, enable: boolean): TweakItem {
  const tweak = store().tweaks.find((t) => t.id === id);
  if (!tweak) throw new Error(`Không tìm thấy tinh chỉnh "${id}".`);
  tweak.applied = enable;
  return tweak;
}

function revertEntry(entry: UndoEntry): void {
  switch (entry.kind) {
    case "startup":
      applyStartup(entry.target, Boolean(entry.before));
      return;
    case "service":
      applyService(entry.target, String(entry.before) as ServiceStartMode);
      return;
    case "power_plan":
      applyPowerPlan(String(entry.before));
      return;
    case "tweak":
      applyTweakState(entry.target as TweakId, Boolean(entry.before));
      return;
    case "gpu_pref": {
      const list = store().gpuPreferences;
      const idx = list.findIndex((g) => g.exe_path.toLowerCase() === entry.target.toLowerCase());
      if (entry.before === null) {
        if (idx >= 0) list.splice(idx, 1);
      } else if (idx >= 0) {
        list[idx].preference = entry.before as GpuPreferenceMode;
      } else {
        list.push({ exe_path: entry.target, preference: entry.before as GpuPreferenceMode });
      }
      return;
    }
  }
}

function rollbackOne(action: ActionRecord, report: RollbackReport): void {
  if (action.rolled_back) return;
  report.total_attempted += 1;
  const entry = store().undo.get(action.action_id);
  if (!entry) {
    report.failed.push({
      action_id: action.action_id,
      target: action.target,
      error: "Không tìm thấy snapshot khôi phục.",
    });
    return;
  }
  try {
    revertEntry(entry);
    action.rolled_back = true;
    action.rolled_back_at = nowIso();
    report.succeeded += 1;
  } catch (err) {
    report.failed.push({
      action_id: action.action_id,
      target: action.target,
      error: err instanceof Error ? err.message : String(err),
    });
  }
}

const preview = {
  async getUacStatus(): Promise<UacStatus> {
    await delay(40);
    return {
      is_admin: false,
      can_elevate: true,
      mode_label: "Standard User",
    };
  },

  async restartAsAdmin(): Promise<void> {
    await delay(100);
    throw new Error("Đang chạy ở chế độ xem trước trình duyệt; hãy mở WinTuneStudio.exe để nâng quyền UAC.");
  },

  async getTelemetrySnapshot(): Promise<TelemetrySnapshot> {
    await delay(25);
    return buildTelemetry();
  },

  async runQuickHealthScan(): Promise<QuickHealthResponse> {
    await delay(380);
    const s = store();
    const telemetry = buildTelemetry();
    const junkBytes = s.junk.reduce((sum, j) => sum + j.total_bytes, 0);
    const enabledStartup = s.startup.filter((x) => x.enabled).length;
    const issues: string[] = [];
    const recommendations: string[] = [];

    const freePct = (telemetry.ram_available_mb / telemetry.ram_total_mb) * 100;
    if (freePct < 40) {
      issues.push(`RAM khả dụng đang còn ${freePct.toFixed(1)}% (${telemetry.ram_available_mb} MB).`);
      recommendations.push("Dọn Working Set & Standby List để giải phóng thêm bộ nhớ trống.");
    }
    if (junkBytes > 500 * MB) {
      issues.push(`Phát hiện ${(junkBytes / GB).toFixed(2)} GB tệp rác & cache có thể dọn.`);
      recommendations.push("Vào mục Dọn dẹp, quét Dry-run và xóa các nhóm tệp tạm không cần thiết.");
    }
    if (enabledStartup >= 3) {
      issues.push(`Có ${enabledStartup} ứng dụng đang tự chạy khi khởi động Windows.`);
      recommendations.push("Tắt bớt các ứng dụng ít dùng trong mục Khởi động & Dịch vụ.");
    }

    const score = Math.max(35, 100 - issues.length * 14);
    const grade: HealthGrade =
      score >= 90 ? "Excellent" : score >= 75 ? "Good" : score >= 50 ? "Fair" : "NeedsAttention";

    return {
      report: { score, grade, issues, recommendations },
      telemetry,
      junk_bytes: junkBytes,
      enabled_startup_count: enabledStartup,
    };
  },

  async getTopProcesses(limit: number, includeProtected: boolean): Promise<ProcessMemInfo[]> {
    await delay(80);
    const rows: ProcessMemInfo[] = [
      { pid: 4120, name: "chrome.exe", memory_mb: 1840, is_protected: false },
      { pid: 7788, name: "Code.exe", memory_mb: 1120, is_protected: false },
      { pid: 9012, name: "Discord.exe", memory_mb: 485, is_protected: false },
      { pid: 1044, name: "MsMpEng.exe", memory_mb: 342, is_protected: true },
      { pid: 816, name: "svchost.exe", memory_mb: 298, is_protected: true },
      { pid: 644, name: "lsass.exe", memory_mb: 64, is_protected: true },
      { pid: 5533, name: "OneDrive.exe", memory_mb: 176, is_protected: false },
      { pid: 6640, name: "Spotify.exe", memory_mb: 152, is_protected: false },
    ];
    return rows.filter((p) => includeProtected || !p.is_protected).slice(0, Math.max(0, limit));
  },

  async optimizeMemoryNow(purgeStandby: boolean): Promise<MemoryCleanResult> {
    await delay(420);
    const s = store();
    const beforeAvail = RAM_TOTAL_MB - s.memInUseMb;
    const trimmed = Math.min(Math.max(0, s.memInUseMb - 5800), 1450);
    s.memInUseMb -= trimmed;
    if (purgeStandby) s.memStandbyMb = 320;
    const afterAvail = RAM_TOTAL_MB - s.memInUseMb;
    return {
      before_available_mb: beforeAvail,
      after_available_mb: afterAvail,
      freed_mb: afterAvail - beforeAvail,
      trimmed_processes: 29,
      skipped_protected: 14,
      standby_purged: purgeStandby,
      warnings: purgeStandby
        ? []
        : ["Chỉ dọn Working Set; Standby List được giữ nguyên theo tùy chọn."],
    };
  },

  async getAutoCleanConfig(): Promise<AutoCleanConfig> {
    await delay(30);
    return clone(store().autoClean);
  },

  async updateAutoCleanConfig(config: AutoCleanConfig): Promise<AutoCleanConfig> {
    await delay(60);
    if (config.cooldown_secs < 30) throw new Error("Thời gian chờ (cooldown) tối thiểu là 30 giây.");
    if (config.threshold_free_pct <= 0 || config.threshold_free_pct > 90) {
      throw new Error("Ngưỡng % RAM trống phải trong khoảng (0, 90].");
    }
    store().autoClean = clone(config);
    return clone(config);
  },

  async listStartupItems(): Promise<StartupItem[]> {
    await delay(100);
    return clone(store().startup);
  },

  async toggleStartupItem(
    id: string,
    enabled: boolean,
    createRestorePoint: boolean,
  ): Promise<ActionRecord> {
    await delay(140);
    const item = store().startup.find((x) => x.id === id);
    if (!item) throw new Error(`Không tìm thấy mục khởi động "${id}".`);
    const before = item.enabled;
    applyStartup(id, enabled);
    const session = beginSession(`Khởi động: ${item.name}`, createRestorePoint);
    return clone(
      recordAction(
        session,
        "startup",
        "StartupServices",
        "StartupToggle",
        item.risk_level,
        id,
        `${enabled ? "Bật" : "Tắt"} khởi động cùng Windows: ${item.name}`,
        before,
        enabled,
      ),
    );
  },

  async listServices(): Promise<ServiceItem[]> {
    await delay(100);
    return clone(store().services);
  },

  async setServiceMode(
    name: string,
    mode: ServiceStartMode,
    createRestorePoint: boolean,
  ): Promise<ActionRecord> {
    await delay(160);
    const svc = store().services.find((x) => x.name.toLowerCase() === name.toLowerCase());
    if (!svc) throw new Error(`Không tìm thấy dịch vụ "${name}".`);
    const before = svc.start_mode;
    applyService(name, mode);
    const session = beginSession(`Dịch vụ: ${svc.name}`, createRestorePoint);
    return clone(
      recordAction(
        session,
        "service",
        "StartupServices",
        "ServiceStartType",
        svc.risk_level,
        svc.name,
        `Đổi chế độ dịch vụ ${svc.name}: ${before} -> ${mode}`,
        before,
        mode,
      ),
    );
  },

  async scanJunkCategories(): Promise<JunkScanItem[]> {
    store().cancelled = false;
    await delay(480);
    if (store().cancelled) throw new Error("Thao tác quét rác đã bị hủy.");
    return clone(store().junk);
  },

  async cleanJunkCategories(
    items: JunkScanItem[],
    selected: JunkCategoryId[],
  ): Promise<CleanReport> {
    const s = store();
    s.cancelled = false;
    await delay(650);
    if (s.cancelled) {
      return { deleted_files: 0, freed_bytes: 0, skipped_locked: 0, errors: [], cancelled: true };
    }
    const chosen = items.filter((i) => selected.includes(i.category));
    let freed = 0;
    let deleted = 0;
    let skipped = 0;
    for (const item of chosen) {
      const locked = item.category === "BrowserCache" ? 12 : item.file_count > 10 ? 2 : 0;
      const cleanCount = Math.max(0, item.file_count - locked);
      const ratio = item.file_count === 0 ? 1 : cleanCount / item.file_count;
      const bytes = Math.round(item.total_bytes * ratio);
      freed += bytes;
      deleted += cleanCount;
      skipped += locked;
      const live = s.junk.find((j) => j.category === item.category);
      if (live) {
        live.file_count = locked;
        live.total_bytes = Math.max(0, item.total_bytes - bytes);
      }
    }
    return {
      deleted_files: deleted,
      freed_bytes: freed,
      skipped_locked: skipped,
      errors: [],
      cancelled: false,
    };
  },

  async cancelCurrentOperation(): Promise<void> {
    store().cancelled = true;
    await delay(20);
  },

  async listPowerPlans(): Promise<PowerPlanInfo[]> {
    await delay(60);
    return clone(store().powerPlans);
  },

  async setPowerPlan(guid: string): Promise<ActionRecord> {
    await delay(100);
    const s = store();
    const before = s.powerPlans.find((p) => p.is_active)?.guid ?? guid;
    const target = applyPowerPlan(guid);
    const session = beginSession(`Power Plan: ${target.name}`, false);
    return clone(
      recordAction(
        session,
        "power_plan",
        "Tweaks",
        "PowerPlan",
        "Safe",
        "active_power_plan",
        `Chuyển Power Plan sang ${target.name}`,
        before,
        guid,
      ),
    );
  },

  async listTweaks(): Promise<TweakItem[]> {
    await delay(60);
    return clone(store().tweaks);
  },

  async applySingleTweak(
    id: TweakId,
    enable: boolean,
    createRestorePoint: boolean,
  ): Promise<ActionRecord> {
    await delay(160);
    const t = store().tweaks.find((x) => x.id === id);
    if (!t) throw new Error(`Không tìm thấy tinh chỉnh "${id}".`);
    const before = t.applied;
    applyTweakState(id, enable);
    const session = beginSession(`Tinh chỉnh: ${t.name}`, createRestorePoint);
    return clone(
      recordAction(
        session,
        "tweak",
        "Tweaks",
        "RegistrySet",
        t.risk_level,
        `${t.registry_key}\\${t.value_name}`,
        `${t.name} (${enable ? "Bật" : "Mặc định"})`,
        before,
        enable,
        t.risk_level === "Safe" ? null : "C:\\Users\\Preview\\AppData\\Local\\WinTuneStudio\\backups\\reg\\snapshot.reg",
      ),
    );
  },

  async applyTweakPreset(
    preset: TweakPreset,
    createRestorePoint: boolean,
  ): Promise<PresetApplyResponse> {
    await delay(420);
    const s = store();
    const labelMap: Record<TweakPreset, string> = {
      OfficeSmooth: "Preset: Laptop Văn Phòng (Mượt + Mát)",
      GamingHeavy: "Preset: Gaming / Đa nhiệm nặng",
      WindowsDefault: "Preset: Mặc định Windows",
    };
    const session = beginSession(labelMap[preset], createRestorePoint);
    const messages: string[] = [];
    const targetPlan =
      preset === "GamingHeavy"
        ? "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c"
        : "381b4222-f694-41f0-9685-ff5bb260df2e";
    const oldPlan = s.powerPlans.find((p) => p.is_active)?.guid ?? targetPlan;
    const planInfo = applyPowerPlan(targetPlan);
    recordAction(
      session,
      "power_plan",
      "Tweaks",
      "PowerPlan",
      "Safe",
      "active_power_plan",
      `Power Plan -> ${planInfo.name}`,
      oldPlan,
      targetPlan,
    );
    messages.push(`Power Plan (${planInfo.name}): thành công`);

    const enable = preset !== "WindowsDefault";
    let succeeded = 1;
    for (const tid of PRESET_TWEAKS[preset]) {
      const t = s.tweaks.find((x) => x.id === tid);
      if (!t) continue;
      const before = t.applied;
      applyTweakState(tid, enable);
      recordAction(
        session,
        "tweak",
        "Tweaks",
        "RegistrySet",
        t.risk_level,
        `${t.registry_key}\\${t.value_name}`,
        `${t.name} (${enable ? "Bật" : "Mặc định"})`,
        before,
        enable,
      );
      succeeded += 1;
      messages.push(`${t.name}: thành công`);
    }

    return clone({
      session,
      summary: {
        operation_id: uid(),
        module: "Tweaks",
        title: labelMap[preset],
        started_at: session.created_at,
        finished_at: nowIso(),
        succeeded,
        failed: 0,
        skipped: 0,
        cancelled: false,
        messages,
      },
    });
  },

  async listAppGpuPreferences(): Promise<AppGpuPreference[]> {
    await delay(50);
    return clone(store().gpuPreferences);
  },

  async setAppGpuPreference(
    exePath: string,
    preference: GpuPreferenceMode,
  ): Promise<ActionRecord> {
    await delay(110);
    const clean = exePath.trim().replace(/^"+|"+$/g, "");
    if (clean.length <= 4 || !clean.toLowerCase().endsWith(".exe")) {
      throw new Error("Đường dẫn ứng dụng không hợp lệ (cần đường dẫn file .exe hợp lệ).");
    }
    const list = store().gpuPreferences;
    const existing = list.find((g) => g.exe_path.toLowerCase() === clean.toLowerCase());
    const before = existing ? existing.preference : null;
    if (existing) existing.preference = preference;
    else list.push({ exe_path: clean, preference });

    const fileName = clean.split(/[/\\]/).pop() ?? clean;
    const session = beginSession(`GPU ưu tiên: ${fileName}`, false);
    return clone(
      recordAction(
        session,
        "gpu_pref",
        "Tweaks",
        "RegistrySet",
        "Safe",
        clean,
        `Ưu tiên GPU (${preference}) cho ${fileName}`,
        before,
        preference,
      ),
    );
  },

  async removeAppGpuPreference(exePath: string): Promise<ActionRecord> {
    await delay(100);
    const clean = exePath.trim().replace(/^"+|"+$/g, "");
    const list = store().gpuPreferences;
    const idx = list.findIndex((g) => g.exe_path.toLowerCase() === clean.toLowerCase());
    const before = idx >= 0 ? list[idx].preference : null;
    if (idx >= 0) list.splice(idx, 1);

    const fileName = clean.split(/[/\\]/).pop() ?? clean;
    const session = beginSession(`Xóa cấu hình GPU: ${fileName}`, false);
    return clone(
      recordAction(
        session,
        "gpu_pref",
        "Tweaks",
        "RegistryDelete",
        "Safe",
        clean,
        `Xóa cấu hình ưu tiên GPU của ${fileName}`,
        before,
        null,
      ),
    );
  },

  async listAuditSessions(): Promise<SessionRecord[]> {
    await delay(80);
    return clone(store().sessions);
  },

  async createManualRestorePoint(description: string): Promise<RestorePointResult> {
    await delay(500);
    if (!description.trim()) throw new Error("Vui lòng nhập mô tả điểm khôi phục.");
    store().restorePointSeq += 1;
    return {
      created: true,
      description: description.trim(),
      warning: null,
      remediation: null,
    };
  },

  async rollbackAction(actionId: string): Promise<RollbackReport> {
    await delay(220);
    for (const session of store().sessions) {
      const action = session.actions.find((a) => a.action_id === actionId);
      if (action) {
        const report: RollbackReport = {
          session_id: session.session_id,
          total_attempted: 0,
          succeeded: 0,
          failed: [],
        };
        rollbackOne(action, report);
        return report;
      }
    }
    throw new Error(`Không tìm thấy thao tác "${actionId}".`);
  },

  async rollbackSession(sessionId: string): Promise<RollbackReport> {
    await delay(300);
    const session = store().sessions.find((s) => s.session_id === sessionId);
    if (!session) throw new Error(`Không tìm thấy phiên "${sessionId}".`);
    const report: RollbackReport = {
      session_id: session.session_id,
      total_attempted: 0,
      succeeded: 0,
      failed: [],
    };
    for (const action of [...session.actions].reverse()) {
      rollbackOne(action, report);
    }
    return report;
  },

  async getAppPaths(): Promise<AppPathsDto> {
    await delay(25);
    return {
      root: "%LOCALAPPDATA%\\WinTuneStudio",
      logs_dir: "%LOCALAPPDATA%\\WinTuneStudio\\logs",
      backups_dir: "%LOCALAPPDATA%\\WinTuneStudio\\backups",
      audit_ledger_path: "%LOCALAPPDATA%\\WinTuneStudio\\backups\\audit_ledger.json",
    };
  },
};

function call<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  return invoke<T>(cmd, args);
}

export const api = {
  getUacStatus: (): Promise<UacStatus> =>
    isTauriRuntime() ? call<UacStatus>("get_uac_status") : preview.getUacStatus(),
  restartAsAdmin: (): Promise<void> =>
    isTauriRuntime() ? call<void>("restart_as_admin") : preview.restartAsAdmin(),
  getTelemetrySnapshot: (): Promise<TelemetrySnapshot> =>
    isTauriRuntime() ? call<TelemetrySnapshot>("get_telemetry_snapshot") : preview.getTelemetrySnapshot(),
  runQuickHealthScan: (): Promise<QuickHealthResponse> =>
    isTauriRuntime() ? call<QuickHealthResponse>("run_quick_health_scan") : preview.runQuickHealthScan(),
  getTopProcesses: (limit: number, includeProtected: boolean): Promise<ProcessMemInfo[]> =>
    isTauriRuntime()
      ? call<ProcessMemInfo[]>("get_top_processes", { limit, includeProtected })
      : preview.getTopProcesses(limit, includeProtected),
  optimizeMemoryNow: (purgeStandby: boolean): Promise<MemoryCleanResult> =>
    isTauriRuntime()
      ? call<MemoryCleanResult>("optimize_memory_now", { purgeStandby })
      : preview.optimizeMemoryNow(purgeStandby),
  getAutoCleanConfig: (): Promise<AutoCleanConfig> =>
    isTauriRuntime() ? call<AutoCleanConfig>("get_auto_clean_config") : preview.getAutoCleanConfig(),
  updateAutoCleanConfig: (config: AutoCleanConfig): Promise<AutoCleanConfig> =>
    isTauriRuntime()
      ? call<AutoCleanConfig>("update_auto_clean_config", { config })
      : preview.updateAutoCleanConfig(config),
  listStartupItems: (): Promise<StartupItem[]> =>
    isTauriRuntime() ? call<StartupItem[]>("list_startup_items") : preview.listStartupItems(),
  toggleStartupItem: (id: string, enabled: boolean, createRestorePoint: boolean): Promise<ActionRecord> =>
    isTauriRuntime()
      ? call<ActionRecord>("toggle_startup_item", { id, enabled, createRestorePoint })
      : preview.toggleStartupItem(id, enabled, createRestorePoint),
  listServices: (): Promise<ServiceItem[]> =>
    isTauriRuntime() ? call<ServiceItem[]>("list_services") : preview.listServices(),
  setServiceMode: (
    name: string,
    mode: ServiceStartMode,
    createRestorePoint: boolean,
  ): Promise<ActionRecord> =>
    isTauriRuntime()
      ? call<ActionRecord>("set_service_mode", { name, mode, createRestorePoint })
      : preview.setServiceMode(name, mode, createRestorePoint),
  scanJunkCategories: (): Promise<JunkScanItem[]> =>
    isTauriRuntime() ? call<JunkScanItem[]>("scan_junk_categories") : preview.scanJunkCategories(),
  cleanJunkCategories: (items: JunkScanItem[], selected: JunkCategoryId[]): Promise<CleanReport> =>
    isTauriRuntime()
      ? call<CleanReport>("clean_junk_categories", { items, selected })
      : preview.cleanJunkCategories(items, selected),
  cancelCurrentOperation: (): Promise<void> =>
    isTauriRuntime() ? call<void>("cancel_current_operation") : preview.cancelCurrentOperation(),
  listPowerPlans: (): Promise<PowerPlanInfo[]> =>
    isTauriRuntime() ? call<PowerPlanInfo[]>("list_power_plans") : preview.listPowerPlans(),
  setPowerPlan: (guid: string): Promise<ActionRecord> =>
    isTauriRuntime() ? call<ActionRecord>("set_power_plan", { guid }) : preview.setPowerPlan(guid),
  listTweaks: (): Promise<TweakItem[]> =>
    isTauriRuntime() ? call<TweakItem[]>("list_tweaks") : preview.listTweaks(),
  applySingleTweak: (
    id: TweakId,
    enable: boolean,
    createRestorePoint: boolean,
  ): Promise<ActionRecord> =>
    isTauriRuntime()
      ? call<ActionRecord>("apply_single_tweak", { id, enable, createRestorePoint })
      : preview.applySingleTweak(id, enable, createRestorePoint),
  applyTweakPreset: (preset: TweakPreset, createRestorePoint: boolean): Promise<PresetApplyResponse> =>
    isTauriRuntime()
      ? call<PresetApplyResponse>("apply_tweak_preset", { preset, createRestorePoint })
      : preview.applyTweakPreset(preset, createRestorePoint),
  listAppGpuPreferences: (): Promise<AppGpuPreference[]> =>
    isTauriRuntime()
      ? call<AppGpuPreference[]>("list_app_gpu_preferences")
      : preview.listAppGpuPreferences(),
  setAppGpuPreference: (exePath: string, preference: GpuPreferenceMode): Promise<ActionRecord> =>
    isTauriRuntime()
      ? call<ActionRecord>("set_app_gpu_preference", { exePath, preference })
      : preview.setAppGpuPreference(exePath, preference),
  removeAppGpuPreference: (exePath: string): Promise<ActionRecord> =>
    isTauriRuntime()
      ? call<ActionRecord>("remove_app_gpu_preference", { exePath })
      : preview.removeAppGpuPreference(exePath),
  listAuditSessions: (): Promise<SessionRecord[]> =>
    isTauriRuntime() ? call<SessionRecord[]>("list_audit_sessions") : preview.listAuditSessions(),
  createManualRestorePoint: (description: string): Promise<RestorePointResult> =>
    isTauriRuntime()
      ? call<RestorePointResult>("create_manual_restore_point", { description })
      : preview.createManualRestorePoint(description),
  rollbackAction: (actionId: string): Promise<RollbackReport> =>
    isTauriRuntime()
      ? call<RollbackReport>("rollback_action", { actionId })
      : preview.rollbackAction(actionId),
  rollbackSession: (sessionId: string): Promise<RollbackReport> =>
    isTauriRuntime()
      ? call<RollbackReport>("rollback_session", { sessionId })
      : preview.rollbackSession(sessionId),
  getAppPaths: (): Promise<AppPathsDto> =>
    isTauriRuntime() ? call<AppPathsDto>("get_app_paths") : preview.getAppPaths(),
} as const;
