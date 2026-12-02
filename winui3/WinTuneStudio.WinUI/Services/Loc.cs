using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text.Json;

namespace WinTuneStudio.WinUI.Services;

public enum AppLanguage
{
    Vi,
    En,
    ZhCn
}

public static class Loc
{
    private static readonly CultureInfo ViCulture = new("vi-VN");
    private static readonly CultureInfo EnCulture = new("en-US");
    private static readonly CultureInfo ZhCulture = new("zh-CN");

    private static AppLanguage _current = LoadInitialLanguage();

    public static event Action? LanguageChanged;

    public static AppLanguage Current => _current;

    public static CultureInfo Culture => _current switch
    {
        AppLanguage.En => EnCulture,
        AppLanguage.ZhCn => ZhCulture,
        _ => ViCulture
    };

    public static string Code => _current switch
    {
        AppLanguage.En => "en",
        AppLanguage.ZhCn => "zh-CN",
        _ => "vi"
    };

    public static void SetLanguage(AppLanguage lang)
    {
        if (_current == lang) return;
        _current = lang;
        SaveLanguage(lang);
        LanguageChanged?.Invoke();
    }

    public static void SetLanguageByCode(string code)
    {
        AppLanguage next = code switch
        {
            "en" => AppLanguage.En,
            "zh-CN" => AppLanguage.ZhCn,
            _ => AppLanguage.Vi
        };
        SetLanguage(next);
    }

    private static string GetSettingsPath()
    {
        string localAppData = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
        return Path.Combine(localAppData, "WinTune", "ui_settings.json");
    }

    private static AppLanguage LoadInitialLanguage()
    {
        try
        {
            string path = GetSettingsPath();
            if (!File.Exists(path)) return AppLanguage.Vi;
            string json = File.ReadAllText(path);
            using var doc = JsonDocument.Parse(json);
            if (doc.RootElement.TryGetProperty("language", out var prop))
            {
                return prop.GetString() switch
                {
                    "en" => AppLanguage.En,
                    "zh-CN" => AppLanguage.ZhCn,
                    _ => AppLanguage.Vi
                };
            }
        }
        catch
        {
            // Fall back cleanly to Vietnamese.
        }
        return AppLanguage.Vi;
    }

    private static void SaveLanguage(AppLanguage lang)
    {
        try
        {
            string path = GetSettingsPath();
            string? dir = Path.GetDirectoryName(path);
            if (!string.IsNullOrEmpty(dir))
            {
                Directory.CreateDirectory(dir);
            }
            string code = lang switch
            {
                AppLanguage.En => "en",
                AppLanguage.ZhCn => "zh-CN",
                _ => "vi"
            };
            File.WriteAllText(path, JsonSerializer.Serialize(new { language = code }));
        }
        catch
        {
            // Ignore persistence errors in restricted environments.
        }
    }

    private static readonly Dictionary<string, (string Vi, string En, string Zh)> Strings = new()
    {
        // Nav & Shell
        ["nav_dashboard"] = ("Tổng quan", "Dashboard", "系统概览"),
        ["nav_memory"] = ("RAM & Bộ nhớ", "RAM & Memory", "内存优化"),
        ["nav_startup"] = ("Khởi động & Dịch vụ", "Startup & Services", "启动与服务"),
        ["nav_cleaner"] = ("Dọn rác & Cache", "Junk Cleaner", "垃圾清理"),
        ["nav_tweaks"] = ("Nguồn & Tinh chỉnh", "Power & Tweaks", "电源与调优"),
        ["nav_safety"] = ("Trung tâm An toàn", "Safety Center", "安全中心"),
        ["theme_dark"] = ("Giao diện: Tối", "Theme: Dark", "主题：深色"),
        ["theme_light"] = ("Giao diện: Sáng", "Theme: Light", "主题：浅色"),
        ["uac_checking"] = ("Đang kiểm tra UAC...", "Checking UAC...", "正在检查 UAC..."),
        ["uac_admin"] = ("Administrator", "Administrator", "管理员"),
        ["uac_standard"] = ("Standard User", "Standard User", "标准用户"),
        ["uac_elevate"] = ("Mở lại bằng quyền Admin", "Restart as Admin", "以管理员重启"),
        ["uac_elevate_err"] = ("Không thể nâng quyền Administrator", "Failed to restart as Admin", "无法以管理员身份重启"),
        ["init_err"] = ("Lỗi khởi tạo lõi Rust", "Core initialization failed", "Rust 内核初始化失败"),

        // Common & Risk & Labels
        ["risk_safe"] = ("An toàn", "Safe", "安全"),
        ["risk_moderate"] = ("Trung bình", "Moderate", "中等"),
        ["risk_advanced"] = ("Nâng cao", "Advanced", "高级"),
        ["grade_excellent"] = ("Xuất sắc", "Excellent", "极佳"),
        ["grade_good"] = ("Tốt", "Good", "良好"),
        ["grade_fair"] = ("Trung bình", "Fair", "一般"),
        ["grade_attention"] = ("Cần tối ưu", "Needs Attention", "需要优化"),
        ["src_hkcu"] = ("Registry (User)", "Registry (HKCU)", "注册表 (当前用户)"),
        ["src_hklm"] = ("Registry (Máy)", "Registry (HKLM)", "注册表 (本机)"),
        ["src_folder"] = ("Thư mục Startup", "Startup Folder", "启动文件夹"),
        ["src_task"] = ("Task Scheduler", "Task Scheduler", "任务计划"),
        ["svc_running"] = ("Đang chạy", "Running", "正在运行"),
        ["svc_stopped"] = ("Đã dừng", "Stopped", "已停止"),
        ["svc_paused"] = ("Tạm dừng", "Paused", "已暂停"),
        ["svc_pending"] = ("Đang chuyển", "Pending", "正在切换"),
        ["mode_auto"] = ("Tự động", "Automatic", "自动"),
        ["mode_manual"] = ("Thủ công", "Manual", "手动"),
        ["mode_disabled"] = ("Vô hiệu hóa", "Disabled", "禁用"),
        ["gpu_high"] = ("Hiệu năng cao (GPU rời)", "High Performance (dGPU)", "高性能（独立显卡）"),
        ["gpu_save"] = ("Tiết kiệm pin (iGPU)", "Power Saving (iGPU)", "节能（集成显卡）"),
        ["gpu_default"] = ("Mặc định Windows", "Windows Default", "Windows 默认"),
        ["btn_refresh"] = ("Làm mới", "Refresh", "刷新"),
        ["need_admin"] = ("Cần Admin", "Admin Required", "需要管理员"),
        ["need_reboot"] = ("Khởi động lại", "Reboot Needed", "需要重启"),
        ["protected"] = ("Được bảo vệ", "Protected", "受保护"),
        ["protected_whitelist"] = ("Bảo vệ (Whitelist)", "Protected (Whitelist)", "受保护（白名单）"),
        ["on"] = ("Bật", "On", "开启"),
        ["off"] = ("Tắt", "Off", "关闭"),
        ["default_state"] = ("Mặc định", "Default", "默认"),
        ["applied_state"] = ("Đã bật", "Enabled", "已启用"),
        ["files_unit"] = ("tập tin", "files", "个文件"),

        // Dashboard
        ["dash_title"] = ("Tổng quan Hệ thống", "System Dashboard", "系统概览"),
        ["dash_subtitle"] = ("Theo dõi tài nguyên thời gian thực (1 giây/lần) và đánh giá sức khỏe toàn máy.", "Real-time 1s system telemetry and quick machine health diagnostics.", "实时（每秒）监控系统资源并进行一键健康评估。"),
        ["dash_quick_scan"] = ("Quét sức khỏe nhanh", "Quick Health Scan", "快速健康扫描"),
        ["dash_telemetry_err"] = ("Không thể đọc Telemetry", "Failed to read telemetry", "无法读取遥测数据"),
        ["dash_ram_title"] = ("Bộ nhớ RAM", "Memory (RAM)", "内存 (RAM)"),
        ["dash_cpu_title"] = ("Vi xử lý CPU", "Processor (CPU)", "处理器 (CPU)"),
        ["dash_disk_title"] = ("Ổ đĩa & I/O", "Disk & I/O", "磁盘与 I/O"),
        ["dash_disk_sub"] = ("Ổ hệ thống Windows", "Windows System Drive", "Windows 系统盘"),
        ["dash_power_title"] = ("Nguồn & Pin", "Power & Battery", "电源与电池"),
        ["dash_ac_direct"] = ("Nguồn AC trực tiếp", "AC Power (Desktop)", "交流电源直连"),
        ["dash_charging"] = ("Đang sạc", "Charging", "充电中"),
        ["dash_on_battery"] = ("Đang dùng pin", "On Battery", "电池供电"),
        ["dash_diag_title"] = ("Chẩn đoán Sức khỏe Hệ thống", "System Health Diagnostics", "系统健康诊断"),
        ["dash_diag_sub"] = ("Bấm 'Quét sức khỏe nhanh' để phân tích RAM trống, dung lượng rác và ứng dụng khởi động.", "Click 'Quick Health Scan' to inspect free RAM, junk files, and startup load.", "点击“快速健康扫描”分析可用内存、垃圾占用和开机启动项。"),
        ["dash_diag_empty"] = ("Chưa có kết quả quét trong phiên này. Quét hoàn toàn chỉ đọc (Safe Read-only) và không thay đổi hệ thống.", "No scan run yet in this session. Scanning is 100% read-only and makes no changes.", "本次会话尚未扫描。扫描完全只读，不会修改系统设置。"),
        ["dash_issues"] = ("Vấn đề phát hiện", "Detected Issues", "检测到的问题"),
        ["dash_recs"] = ("Khuyến nghị tối ưu", "Recommendations", "优化建议"),
        ["dash_no_issues"] = ("Không phát hiện vấn đề đáng kể.", "No significant issues detected.", "未发现明显问题。"),
        ["dash_healthy"] = ("Hệ thống đang vận hành tối ưu.", "Your system is running optimally.", "系统当前运行状态良好。"),
        ["dash_scan_done_title"] = ("Quick Health Scan hoàn tất", "Quick Health Scan Complete", "快速健康扫描完成"),
        ["dash_scan_fail_title"] = ("Quét sức khỏe thất bại", "Quick Health Scan Failed", "健康扫描失败"),
        ["dash_free_suffix"] = ("trống", "free", "可用"),
        ["dash_standby"] = ("Standby", "Standby", "备用"),
        ["dash_free"] = ("Trống", "Available", "可用"),
        ["dash_clock"] = ("Xung nhịp", "Clock", "主频"),
        ["dash_procs"] = ("tiến trình", "processes", "个进程"),
        ["dash_read"] = ("Đọc", "Read", "读取"),
        ["dash_write"] = ("Ghi", "Write", "写入"),
        ["dash_junk_found"] = ("Rác phát hiện", "Junk detected", "发现垃圾"),
        ["dash_startup_on"] = ("Khởi động đang bật", "Enabled startups", "已启用启动项"),
        ["dash_m_unit"] = ("mục", "items", "项"),

        // Memory
        ["mem_title"] = ("Tối ưu RAM & Bộ nhớ", "RAM & Memory Optimizer", "内存优化"),
        ["mem_subtitle"] = ("Giải phóng Working Set và Standby List qua Win32 API chuẩn, không làm treo tiến trình hệ thống.", "Trim Working Sets and purge Standby List safely using standard Win32 APIs.", "通过标准 Win32 API 释放工作集和备用列表，不影响系统稳定性。"),
        ["mem_ws_only"] = ("Chỉ dọn Working Set", "Working Set Only", "仅清理工作集"),
        ["mem_ws_standby"] = ("Dọn cả Standby List (cần Admin)", "Purge Standby List Too (Admin)", "同时清理备用列表（需管理员）"),
        ["mem_optimize_btn"] = ("Dọn RAM ngay", "Optimize RAM Now", "立即优化内存"),
        ["mem_breakdown"] = ("Phân bổ RAM hiện tại", "Current Memory Breakdown", "当前内存分配"),
        ["mem_in_use"] = ("Đang dùng", "In Use", "使用中"),
        ["mem_standby"] = ("Standby", "Standby", "备用"),
        ["mem_modified"] = ("Modified", "Modified", "已修改"),
        ["mem_available"] = ("Khả dụng", "Available", "可用"),
        ["mem_clean_result"] = ("Kết quả giải phóng", "Optimization Result", "释放结果"),
        ["mem_autoclean"] = ("Tự động dọn RAM nền", "Auto Memory Cleaner", "后台自动内存清理"),
        ["mem_thr_pct"] = ("Ngưỡng trống (%)", "Free Threshold (%)", "空闲阈值 (%)"),
        ["mem_thr_mb"] = ("Hoặc dưới (MB)", "Or Below (MB)", "或低于 (MB)"),
        ["mem_cooldown"] = ("Giãn cách (s)", "Cooldown (s)", "冷却时间 (秒)"),
        ["mem_save_cfg"] = ("Lưu cấu hình Auto-Clean", "Save Auto-Clean Config", "保存自动清理配置"),
        ["mem_top_title"] = ("Top tiến trình sử dụng RAM", "Top Memory-Using Processes", "高内存占用进程"),
        ["mem_top_sub"] = ("Tiến trình hệ thống quan trọng (csrss, lsass, svchost...) được bảo vệ khỏi thao tác trim.", "Critical Windows processes (csrss, lsass, svchost...) are protected from trimming.", "关键系统进程（csrss、lsass、svchost 等）受保护不会被修剪。"),
        ["mem_show_prot"] = ("Hiện tiến trình hệ thống", "Show system processes", "显示系统进程"),
        ["mem_col_pid"] = ("PID", "PID", "PID"),
        ["mem_col_name"] = ("Tên tiến trình", "Process Name", "进程名称"),
        ["mem_col_state"] = ("Trạng thái", "Status", "状态"),
        ["mem_col_ram"] = ("Bộ nhớ RAM", "Memory", "内存占用"),
        ["mem_warn_title"] = ("Lưu ý tối ưu RAM", "Memory Optimization Notice", "内存优化提示"),
        ["mem_done_title"] = ("Đã tối ưu RAM", "RAM Optimized", "内存优化完成"),
        ["mem_fail_title"] = ("Tối ưu RAM thất bại", "RAM Optimization Failed", "内存优化失败"),

        // Startup & Services
        ["ss_title"] = ("Khởi động & Dịch vụ Windows", "Startup & Windows Services", "启动项与 Windows 服务"),
        ["ss_subtitle"] = ("Quản lý ứng dụng khởi động cùng máy và dịch vụ nền, kèm nhãn rủi ro và khóa bảo vệ nhân Windows.", "Manage startup entries and background services with risk ratings and core protection.", "管理开机启动项和后台服务，附带风险等级与核心进程白名单保护。"),
        ["ss_rp_check"] = ("Tạo Restore Point khi sửa", "Create Restore Point on edit", "修改时创建还原点"),
        ["ss_tab_startup"] = ("Khởi động (Startup)", "Startup Apps", "开机启动"),
        ["ss_tab_services"] = ("Dịch vụ (Services)", "Services", "系统服务"),
        ["ss_search_ph"] = ("Tìm theo tên, đường dẫn hoặc mô tả...", "Search by name, path, or description...", "按名称、路径或描述搜索..."),
        ["ss_empty"] = ("Không có mục nào khớp bộ lọc.", "No items match your search filter.", "没有匹配筛选条件的项目。"),

        // Cleaner
        ["cl_title"] = ("Dọn rác & Cache Sâu (Dry-Run)", "Deep Junk & Cache Cleaner (Dry-Run)", "深度垃圾与缓存清理（预扫描）"),
        ["cl_subtitle"] = ("Bắt buộc quét thử (Dry-run) để tính chính xác dung lượng trước khi xóa. File đang bị khóa được bỏ qua an toàn.", "Always performs a Dry-Run scan first before deleting anything. Locked files are safely skipped.", "删除前强制执行预扫描以准确统计空间占用，自动安全跳过被占用的文件。"),
        ["cl_cancel"] = ("Hủy tác vụ", "Cancel", "取消"),
        ["cl_scan"] = ("1. Quét Dry-Run", "1. Dry-Run Scan", "1. 预扫描"),
        ["cl_clean"] = ("2. Dọn các mục đã chọn", "2. Clean Selected", "2. 清理所选项"),
        ["cl_empty"] = ("Bấm '1. Quét Dry-Run' để xem danh sách rác và bộ nhớ đệm.", "Click '1. Dry-Run Scan' to analyze temporary files and caches.", "点击“1. 预扫描”查看垃圾与缓存文件列表。"),
        ["cl_dryrun_title"] = ("Kết quả Dry-Run", "Dry-Run Summary", "预扫描结果"),
        ["cl_done_title"] = ("Dọn rác hoàn tất", "Cleanup Complete", "清理完成"),
        ["cl_none_sel"] = ("Chưa chọn mục nào", "No categories selected", "未选择清理项"),
        ["cl_none_sel_msg"] = ("Vui lòng tích ít nhất 1 nhóm rác trước khi dọn.", "Select at least one category before cleaning.", "请至少勾选一个垃圾分类后再清理。"),

        // Tweaks
        ["tw_title"] = ("Nguồn & Tinh chỉnh Độ mượt", "Power & Smoothness Tweaks", "电源计划与流畅度调优"),
        ["tw_subtitle"] = ("Cấu hình Power Plan, Preset tối ưu 1 chạm, tinh chỉnh Registry an toàn (có Telemetry NVIDIA) và ưu tiên GPU từng ứng dụng.", "Configure Power Plans, one-click Presets, safe Registry tweaks (incl. NVIDIA Telemetry), and Per-App GPU.", "配置电源计划、一键预设、安全注册表调优（含 NVIDIA 遥测）以及单应用显卡偏好。"),
        ["tw_rp_check"] = ("Tự động tạo Restore Point", "Auto-create Restore Point", "自动创建系统还原点"),
        ["tw_presets_title"] = ("Bộ Preset 1 chạm", "One-Click Optimization Presets", "一键优化预设"),
        ["tw_office_title"] = ("Laptop Văn Phòng (Mượt + Mát)", "Office Laptop (Smooth + Cool)", "办公笔记本（流畅 + 低温）"),
        ["tw_office_desc"] = ("Cân bằng hiệu năng & pin (Balanced), tắt hiệu ứng thừa và telemetry nền.", "Balanced power profile, reduced UI animations, and background telemetry off.", "平衡性能与续航，减少多余动画并关闭后台遥测。"),
        ["tw_office_btn"] = ("Áp dụng Văn Phòng", "Apply Office Preset", "应用办公预设"),
        ["tw_gaming_title"] = ("Gaming / Đa nhiệm nặng", "Gaming / Heavy Multitasking", "游戏 / 重度多任务"),
        ["tw_gaming_desc"] = ("Kích hoạt High Performance, bật HAGS, tắt Game DVR và giảm tối đa độ trễ UI.", "High Performance power plan, enable HAGS, disable Game DVR, low UI latency.", "启用高性能电源计划、开启 HAGS、关闭 Game DVR 并降低界面延迟。"),
        ["tw_gaming_btn"] = ("Áp dụng Gaming", "Apply Gaming Preset", "应用游戏预设"),
        ["tw_default_title"] = ("Mặc định Windows", "Windows Default", "Windows 默认设置"),
        ["tw_default_desc"] = ("Đưa Power Plan và toàn bộ các tinh chỉnh giao diện/telemetry về trạng thái mặc định.", "Restore Power Plan and all UI/telemetry tweaks back to Windows defaults.", "将电源计划及所有界面/遥测调优恢复为 Windows 默认状态。"),
        ["tw_default_btn"] = ("Khôi phục Mặc định", "Restore Defaults", "恢复默认"),
        ["tw_plans_title"] = ("Power Plan Hệ thống (powercfg)", "System Power Plans (powercfg)", "系统电源计划 (powercfg)"),
        ["tw_plan_active"] = ("Đang kích hoạt", "Active", "当前启用"),
        ["tw_plan_activate"] = ("Kích hoạt", "Activate", "启用"),
        ["tw_list_title"] = ("Tinh chỉnh Hệ thống & Telemetry", "System & Telemetry Tweaks", "系统与遥测调优"),
        ["tw_gpu_title"] = ("Ưu tiên GPU theo Ứng dụng (DirectX UserGpuPreferences)", "Per-App GPU Preference (DirectX UserGpuPreferences)", "单应用显卡偏好设置 (DirectX)"),
        ["tw_gpu_sub"] = ("Ép game hoặc app đồ họa chạy bằng GPU rời (High Performance) hoặc iGPU tiết kiệm pin qua Registry HKCU.", "Force games or creative apps to use your discrete GPU or power-saving iGPU via HKCU Registry.", "通过注册表为游戏或软件指定独立显卡（高性能）或核显（节能）。"),
        ["tw_gpu_ph"] = ("Đường dẫn file .exe (ví dụ: C:\\Games\\game.exe)", "Executable path (e.g. C:\\Games\\game.exe)", ".exe 程序路径（例如：C:\\Games\\game.exe）"),
        ["tw_gpu_browse"] = ("Chọn file...", "Browse...", "浏览..."),
        ["tw_gpu_add"] = ("Thêm / Cập nhật", "Add / Update", "添加 / 更新"),
        ["tw_gpu_empty"] = ("Chưa có ứng dụng nào được cấu hình GPU riêng.", "No per-app GPU preferences configured yet.", "暂未配置任何独立的应用显卡偏好。"),
        ["tw_gpu_remove"] = ("Xóa", "Remove", "移除"),

        // Safety
        ["sf_title"] = ("Trung tâm An toàn & Lịch sử Rollback", "Safety Center & Rollback History", "安全中心与回滚历史"),
        ["sf_subtitle"] = ("Zero-Brick Policy: Tạo Windows System Restore Point và hoàn tác nguyên trạng từng thao tác hoặc toàn bộ phiên chỉ với 1 chạm.", "Zero-Brick Policy: Create Windows System Restore Points and atomically roll back individual actions or sessions.", "零变砖保障：创建系统还原点并一键原子回滚单项或整次操作。"),
        ["sf_refresh"] = ("Làm mới nhật ký", "Refresh Log", "刷新日志"),
        ["sf_rp_title"] = ("Tạo điểm khôi phục hệ thống (System Restore Point)", "Create System Restore Point", "创建系统还原点"),
        ["sf_rp_default"] = ("WinTune — Sao lưu thủ công", "WinTune — Manual Backup", "WinTune — 手动备份"),
        ["sf_rp_ph"] = ("Mô tả điểm khôi phục...", "Restore point description...", "还原点描述..."),
        ["sf_rp_btn"] = ("Tạo Restore Point", "Create Restore Point", "创建还原点"),
        ["sf_paths_title"] = ("Thư mục Sao lưu & Nhật ký cục bộ", "Local Backups & Audit Ledger", "本地备份与审计日志目录"),
        ["sf_sessions_title"] = ("Nhật ký các phiên thay đổi (Atomic Rollback)", "Change Sessions & Atomic Rollback", "更改会话与一键原子回滚"),
        ["sf_empty"] = ("Chưa có phiên thay đổi nào được ghi nhận.", "No change sessions recorded yet.", "暂无系统更改会话记录。"),
        ["sf_has_rp"] = ("Có Restore Point", "Restore Point Saved", "已创建还原点"),
        ["sf_rb_session"] = ("Hoàn tác cả phiên", "Rollback Session", "回滚整次会话"),
        ["sf_rb_action"] = ("Hoàn tác", "Undo", "撤销"),
        ["sf_rolled_back"] = ("Đã hoàn tác", "Rolled back", "已回滚"),
        ["sf_ops_unit"] = ("thao tác", "actions", "项操作"),
    };

    public static string T(string key)
    {
        if (Strings.TryGetValue(key, out var entry))
        {
            return _current switch
            {
                AppLanguage.En => entry.En,
                AppLanguage.ZhCn => entry.Zh,
                _ => entry.Vi
            };
        }
        return key;
    }

    public static string TranslateTweakName(string id, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (id, _current) switch
        {
            ("MenuShowDelay", AppLanguage.En) => "Instant Menu Popup (MenuShowDelay)",
            ("MenuShowDelay", AppLanguage.ZhCn) => "加快菜单弹出速度 (MenuShowDelay)",
            ("DisableTransparency", AppLanguage.En) => "Disable Window Transparency Effects",
            ("DisableTransparency", AppLanguage.ZhCn) => "关闭系统透明视觉效果",
            ("ReduceAnimations", AppLanguage.En) => "Reduce Window & Taskbar Animations",
            ("ReduceAnimations", AppLanguage.ZhCn) => "减少窗口与任务栏动画",
            ("DisableBackgroundApps", AppLanguage.En) => "Limit UWP Background Apps",
            ("DisableBackgroundApps", AppLanguage.ZhCn) => "限制 UWP 应用后台运行",
            ("DisableGameDvr", AppLanguage.En) => "Disable Xbox Game DVR / Background Recording",
            ("DisableGameDvr", AppLanguage.ZhCn) => "关闭 Xbox Game DVR 后台录制",
            ("EnableHags", AppLanguage.En) => "Hardware-Accelerated GPU Scheduling (HAGS)",
            ("EnableHags", AppLanguage.ZhCn) => "开启硬件加速 GPU 计划 (HAGS)",
            ("DisableNvidiaTelemetry", AppLanguage.En) => "Disable NVIDIA Control Panel Telemetry",
            ("DisableNvidiaTelemetry", AppLanguage.ZhCn) => "关闭 NVIDIA 控制面板遥测",
            _ => viFallback
        };
    }

    public static string TranslateTweakDesc(string id, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (id, _current) switch
        {
            ("MenuShowDelay", AppLanguage.En) => "Reduces submenu opening delay to 20 ms for snappier desktop responsiveness.",
            ("MenuShowDelay", AppLanguage.ZhCn) => "将子菜单弹出延迟降至 20 毫秒，让桌面响应更跟手。",
            ("DisableTransparency", AppLanguage.En) => "Turns off Acrylic/blur transparency to reduce DWM GPU overhead on laptops.",
            ("DisableTransparency", AppLanguage.ZhCn) => "关闭亚克力磨砂透明效果，降低桌面窗口管理器显卡负载。",
            ("ReduceAnimations", AppLanguage.En) => "Minimizes minimize/maximize animations so switching windows feels instant.",
            ("ReduceAnimations", AppLanguage.ZhCn) => "精简窗口最小化与切换动画，提升操作流畅度。",
            ("DisableBackgroundApps", AppLanguage.En) => "Stops Store/UWP apps from running silently in the background and waking CPU.",
            ("DisableBackgroundApps", AppLanguage.ZhCn) => "阻止 Microsoft Store 应用在后台静默运行，节省内存和电量。",
            ("DisableGameDvr", AppLanguage.En) => "Disables background gameplay recording that can cause micro-stutter and FPS drops.",
            ("DisableGameDvr", AppLanguage.ZhCn) => "禁用容易导致掉帧卡顿的后台游戏录屏功能。",
            ("EnableHags", AppLanguage.En) => "Allows supported WDDM 2.7+ GPUs to manage frame scheduling directly (requires reboot).",
            ("EnableHags", AppLanguage.ZhCn) => "允许 WDDM 2.7+ 显卡直接调度渲染队列以降低延迟（需重启生效）。",
            ("DisableNvidiaTelemetry", AppLanguage.En) => "Sets NVIDIA NvControlPanel2 OptInOrOutPreference to 0 to disable telemetry.",
            ("DisableNvidiaTelemetry", AppLanguage.ZhCn) => "将 NVIDIA NvControlPanel2 遥测偏好设为 0 以关闭后台数据收集。",
            _ => viFallback
        };
    }

    public static string TranslateCleanerLabel(string category, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (category, _current) switch
        {
            ("WindowsTemp", AppLanguage.En) => "Windows & User Temp Files",
            ("WindowsTemp", AppLanguage.ZhCn) => "Windows 与用户临时文件",
            ("WindowsUpdateCache", AppLanguage.En) => "Windows Update Download Cache",
            ("WindowsUpdateCache", AppLanguage.ZhCn) => "Windows 更新下载缓存",
            ("DirectXShaderCache", AppLanguage.En) => "DirectX Shader Cache",
            ("DirectXShaderCache", AppLanguage.ZhCn) => "DirectX 着色器缓存",
            ("BrowserCache", AppLanguage.En) => "Browser Cache (Edge / Chrome / Firefox)",
            ("BrowserCache", AppLanguage.ZhCn) => "浏览器缓存（Edge / Chrome / Firefox）",
            ("RecycleBin", AppLanguage.En) => "Recycle Bin",
            ("RecycleBin", AppLanguage.ZhCn) => "回收站",
            ("CrashDumpsLogs", AppLanguage.En) => "Crash Dumps & Old System Logs",
            ("CrashDumpsLogs", AppLanguage.ZhCn) => "系统崩溃转储与旧日志",
            _ => viFallback
        };
    }
}
