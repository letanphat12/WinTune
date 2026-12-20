using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Text.Json;
using System.Text.RegularExpressions;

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
        ["nav_bloatware"] = ("Gỡ Bloatware", "Bloatware Remover", "预装应用清理"),
        ["nav_hardware"] = ("Laptop & OEM", "Laptop & OEM", "笔记本与硬件"),
        ["nav_oem_lenovo"] = ("Lenovo Legion", "Lenovo Legion", "联想 Legion"),
        ["nav_oem_asus"] = ("ASUS ROG / TUF", "ASUS ROG / TUF", "华硕 ROG / TUF"),
        ["nav_safety"] = ("Trung tâm An toàn", "Safety Center", "安全中心"),

        // Lenovo Legion / LOQ Full Native Dashboard (LLT Parity)
        ["ll_sec_power"] = ("Nguồn", "Power", "电源"),
        ["ll_sec_graphics"] = ("Đồ Họa", "Graphics", "显卡"),
        ["ll_sec_display"] = ("Màn hình", "Display", "显示"),
        ["ll_sec_other"] = ("Khác", "Other", "其他"),
        ["ll_sec_locks"] = ("Khóa phím & Touchpad", "Input Locks", "按键与触控板锁定"),
        ["ll_power_mode"] = ("Chế độ", "Power Mode", "性能模式"),
        ["ll_power_mode_desc"] = ("Chuyển đổi các Chế độ hiệu năng. Bạn có thể chuyển đổi giữa các Chế độ với Fn+Q.", "Switch performance profiles. You can also cycle modes with Fn+Q.", "切换性能模式，也可以使用 Fn+Q 快捷键循环切换。"),
        ["ll_mode_custom"] = ("Tùy Chỉnh", "Custom", "自定义"),
        ["ll_bat_mode"] = ("Chế độ Pin", "Battery Mode", "电池模式"),
        ["ll_bat_mode_desc"] = ("Chọn cách pin được sạc.", "Choose how the battery is charged.", "选择电池的充电策略。"),
        ["ll_night_charge"] = ("Sạc pin qua đêm", "Battery Night Charge", "夜间充电保护"),
        ["ll_night_charge_desc"] = ("Khi được bật, thiết bị sẽ sạc tới 80% khi sạc qua đêm và sạc đầy 100% vào thời điểm bạn sử dụng thiết bị này vào buổi sáng.", "Charges up to 80% overnight and tops off to 100% before morning use.", "开启后夜间充电限制在 80%，在您早晨使用前充至 100%。"),
        ["ll_always_usb"] = ("Luôn bật cổng USB", "Always-On USB", "USB 关机充电"),
        ["ll_always_usb_desc"] = ("Sạc các thiết bị khác qua cổng USB, khi máy tính đang Tắt, ở chế độ Ngủ hay ở chế độ Ngủ đông.", "Charge external devices via USB when sleeping, hibernating, or powered off.", "在睡眠、休眠或关机状态下通过 USB 为其他设备充电。"),
        ["ll_usb_sleep"] = ("Chỉ khi ngủ", "When Sleeping", "仅睡眠时"),
        ["ll_usb_always"] = ("Luôn bật", "Always", "始终开启"),
        ["ll_instant_boot"] = ("Khởi động tức thì", "Instant Boot", "通电自启"),
        ["ll_instant_boot_desc"] = ("Khởi động laptop khi kết nối với bộ sạc.", "Boot laptop automatically when charger is connected.", "连接充电器时自动开机。"),
        ["ll_ib_ac"] = ("Bộ sạc AC", "AC Adapter", "AC 电源适配器"),
        ["ll_ib_pd"] = ("USB-PD", "USB-PD", "USB-PD 快充"),
        ["ll_ib_both"] = ("AC & USB-PD", "AC & USB-PD", "AC 与 USB-PD"),
        ["ll_flip_boot"] = ("Mở màn hình để khởi động", "Flip to Boot", "翻盖开机"),
        ["ll_flip_boot_desc"] = ("Khởi động laptop khi bạn mở màn hình.", "Power on the laptop when you open the lid.", "打开屏幕盖子时自动启动笔记本。"),
        ["ll_overdrive"] = ("Phản hồi nhanh", "Panel Overdrive", "屏幕超频响应"),
        ["ll_overdrive_desc"] = ("Cải thiện thời gian phản hồi cho màn hình laptop.", "Improves pixel response time on the built-in display.", "改善笔记本内置屏幕的灰阶响应时间。"),
        ["ll_turn_off_mon"] = ("Tắt tất cả màn hình", "Turn Off All Monitors", "关闭所有显示器"),
        ["ll_turn_off_mon_desc"] = ("Tắt tất cả màn hình được kết nối. Di chuyển chuột hoặc bấm phím bất kỳ trên bàn phím để bật màn hình.", "Turns off all connected displays. Move mouse or press any key to wake.", "关闭所有已连接的显示器，移动鼠标或按任意键唤醒。"),
        ["ll_turn_off_btn"] = ("Tắt", "Turn Off", "关闭"),
        ["ll_gpu_mode"] = ("Chế độ hoạt động của GPU", "GPU Working Mode", "显卡工作模式"),
        ["ll_gpu_mode_desc"] = ("Chọn chế độ hoạt động của GPU dựa trên cách bạn sử dụng máy tính và tình trạng nguồn điện. Chuyển đổi giữa các chế độ có thể cần phải khởi động lại.", "Choose GPU mode depending on power and workload. Switching may require a reboot.", "根据使用场景与供电状态选择显卡模式，切换后可能需要重启。"),
        ["ll_gpu_hybrid"] = ("Hybrid", "Hybrid", "混合模式 (Hybrid)"),
        ["ll_gpu_igpu"] = ("Chỉ iGPU (Hybrid)", "Hybrid-iGPU Only", "纯核显模式"),
        ["ll_gpu_auto"] = ("Hybrid-Auto", "Hybrid-Auto", "自动混合模式"),
        ["ll_gpu_dgpu"] = ("GPU rời", "dGPU Only", "独显直连 (dGPU)"),
        ["ll_dgpu_title"] = ("GPU rời", "Discrete GPU", "独立显卡"),
        ["ll_dgpu_desc"] = ("Tắt GPU rời nếu nó bị kích hoạt không cần thiết.", "Reset or close apps keeping the discrete GPU awake.", "当独立显卡被不必要地唤醒时进行重置或结束占用程序。"),
        ["ll_dgpu_active"] = ("Kích hoạt", "Active", "已激活"),
        ["ll_dgpu_inactive"] = ("Nghỉ", "Inactive", "空闲"),
        ["ll_dgpu_off"] = ("Đã tắt", "Powered Off", "已断电"),
        ["ll_dgpu_deactivate"] = ("Ngắt kích hoạt", "Deactivate", "停用"),
        ["ll_dgpu_restart"] = ("Khởi động lại dGPU", "Restart dGPU", "重启独立显卡"),
        ["ll_dgpu_kill"] = ("Đóng ứng dụng đang dùng dGPU", "Kill dGPU Apps", "结束占用独显的程序"),
        ["ll_gpu_oc"] = ("Ép xung GPU", "GPU Overclock", "显卡超频"),
        ["ll_gpu_oc_desc"] = ("Tăng hiệu năng máy bằng cách ép xung GPU rời.", "Boost performance via safe NVAPI clock offsets (auto-resets if rejected).", "通过安全 NVAPI 频率偏移提升独显性能（拒绝时自动重置）。"),
        ["ll_gpu_oc_dialog_title"] = ("Cài đặt Ép xung GPU (NVAPI)", "GPU Overclock Settings (NVAPI)", "显卡超频设置 (NVAPI)"),
        ["ll_gpu_oc_core"] = ("Core Clock Offset (MHz)", "Core Clock Offset (MHz)", "核心频率偏移 (MHz)"),
        ["ll_gpu_oc_mem"] = ("Memory Clock Offset (MHz)", "Memory Clock Offset (MHz)", "显存频率偏移 (MHz)"),
        ["ll_gpu_oc_warn"] = ("Tắt công tắc Ép xung GPU để đưa offset về 0 MHz ngay lập tức.", "Turn off GPU Overclock to immediately reset offsets to 0 MHz.", "关闭显卡超频开关即可立即将频率偏移归零。"),
        ["ll_mic"] = ("Micrô", "Microphone", "麦克风"),
        ["ll_mic_desc"] = ("Khi tắt, microphone sẽ bị tắt tiếng.", "When off, all active microphones are muted.", "关闭时将静音所有活动麦克风。"),
        ["ll_kbd_light"] = ("Đèn nền bàn phím", "Keyboard Backlight", "键盘背光"),
        ["ll_kbd_light_desc"] = ("Bạn có thể thay đổi độ sáng đèn nền phím bằng Fn+Space.", "You can also cycle backlight brightness with Fn+Space.", "也可以使用 Fn+Space 快捷键调节键盘背光亮度。"),
        ["ll_light_low"] = ("Thấp", "Low", "低"),
        ["ll_light_high"] = ("Cao", "High", "高"),
        ["ll_panel_logo"] = ("Đèn logo", "Panel Logo Light", "A面 Logo 灯光"),
        ["ll_panel_logo_desc"] = ("Bật hoặc tắt đèn logo laptop.", "Turn the laptop lid logo backlight on or off.", "开启或关闭笔记本顶盖 Logo 灯光。"),
        ["ll_tp_lock"] = ("Khóa Touchpad", "Touchpad Lock", "触控板锁定"),
        ["ll_tp_lock_desc"] = ("Tắt Touchpad.", "Disable the built-in touchpad.", "禁用内置触控板。"),
        ["ll_fn_lock"] = ("Khóa phím Fn", "Fn Lock", "Fn 锁定"),
        ["ll_fn_lock_desc"] = ("Sử dụng các chức năng thứ 2 của hàng phím F1-F12 mà không cần giữ phím Fn.", "Use secondary F1–F12 functions without holding Fn.", "无需按住 Fn 键即可直接使用 F1–F12 副功能。"),
        ["ll_win_lock"] = ("Khóa phím Windows", "Windows Key Lock", "Windows 键锁定"),
        ["ll_win_lock_desc"] = ("Chỉ hoạt động với bàn phím laptop.", "Only applies to the built-in laptop keyboard.", "仅对笔记本内置键盘生效。"),
        ["ll_vantage_warn"] = ("Phát hiện Lenovo Vantage / Legion Zone đang chạy. Dịch vụ hãng có thể ghi đè thiết lập của WinTune.", "Lenovo Vantage or Legion Zone is running and may overwrite WinTune settings.", "检测到 Lenovo Vantage 或 Legion Zone 正在运行，可能会覆盖 WinTune 的设置。"),

        // Lenovo Custom Mode Window (Screenshots 3, 4, 5)
        ["cm_title"] = ("Cài đặt Chế độ Tùy Chỉnh", "Custom Mode Settings", "自定义模式设置"),
        ["cm_preset_label"] = ("Thiết lập đang được sử dụng", "Active Preset", "当前使用预设"),
        ["cm_add_preset"] = ("Thêm", "Add", "新建"),
        ["cm_rename_preset"] = ("Đổi tên", "Rename", "重命名"),
        ["cm_delete_preset"] = ("Xóa", "Delete", "删除"),
        ["cm_tab_cpu"] = ("CPU", "CPU", "CPU"),
        ["cm_tab_gpu"] = ("GPU", "GPU", "GPU"),
        ["cm_tab_fan"] = ("Quạt", "Fan", "风扇"),
        ["cm_tab_adv"] = ("Nâng cao", "Advanced", "高级"),
        ["cm_load"] = ("Tải", "Load", "加载"),
        ["cm_save"] = ("Lưu", "Save", "保存"),
        ["cm_save_close"] = ("Lưu & Đóng", "Save & Close", "保存并关闭"),
        ["cm_reset_default"] = ("Mặc định", "Default", "默认"),
        ["cm_fan_curve_title"] = ("Cài đặt tốc độ quạt", "Fan Speed Curve", "风扇转速曲线"),
        ["cm_fan_curve_desc"] = ("Tốc độ quạt sẽ tự điều chỉnh tùy theo nhiệt độ cao nhất giữa CPU, GPU và cảm biến tản nhiệt. Rê chuột lên từng mốc để xem chi tiết.", "Fan speed follows the highest temperature across CPU, GPU, and thermal sensors.", "风扇转速会根据 CPU、GPU 及散热片最高温度自动调节。"),
        ["cm_fan_speed_axis"] = ("Tốc độ quạt", "Fan Speed", "风扇转速"),
        ["cm_fan_full_title"] = ("Tốc độ quạt tối đa", "Full Fan Speed", "全速风扇模式"),
        ["cm_fan_full_warn"] = ("CẢNH BÁO! Cho quạt chạy 100% tốc độ trong thời gian dài có thể làm giảm tuổi thọ vòng bi quạt. Không nên bật liên tục khi chơi game.", "WARNING! Running fans at 100% continuously may shorten bearing lifespan and increase noise.", "警告！长时间以 100% 全速运行风扇会增加噪音并加速轴承磨损。"),
        ["cm_adv_title"] = ("Thông tin & Tải mặc định Firmware", "Firmware Defaults & Safety", "固件默认值与安全说明"),
        ["cm_adv_desc"] = ("Bạn có thể nạp nhanh bộ giới hạn công suất mặc định của hãng từ các chế độ Quiet / Balanced / Performance bằng nút 'Tải' ở góc trái dưới.", "You can quickly load Lenovo firmware defaults from Quiet, Balanced, or Performance using the 'Load' menu below.", "可通过左下角“加载”菜单快速导入安静 / 平衡 / 野兽模式的固件默认值。"),
        ["cm_cap_CPULongTermPowerLimit"] = ("Giới hạn công suất thời gian dài", "CPU Long Term Power Limit (PL1)", "CPU 长时功耗限制 (PL1)"),
        ["cm_cap_CPULongTermPowerLimit_d"] = ("Lượng điện năng tối đa CPU có thể sử dụng liên tục.", "Maximum sustained power the CPU may draw.", "CPU 可持续使用的最大功耗。"),
        ["cm_cap_CPUShortTermPowerLimit"] = ("Giới hạn công suất thời gian ngắn", "CPU Short Term Power Limit (PL2)", "CPU 短时功耗限制 (PL2)"),
        ["cm_cap_CPUShortTermPowerLimit_d"] = ("Lượng điện năng tối đa CPU có thể sử dụng trong thời gian ngắn.", "Maximum short-duration boost power for the CPU.", "CPU 短时间睿频可用的最大功耗。"),
        ["cm_cap_CPUPeakPowerLimit"] = ("Giới hạn điện năng đỉnh", "CPU Peak Power Limit", "CPU 峰值功耗限制"),
        ["cm_cap_CPUPeakPowerLimit_d"] = ("Lượng điện năng tối đa CPU có thể sử dụng tức thời.", "Instantaneous peak power ceiling for the CPU.", "CPU 瞬时峰值功耗上限。"),
        ["cm_cap_CPUPeakPowerLimit_w"] = ("Vượt quá giới hạn phần cứng có thể khiến hệ thống tắt đột ngột hoặc mất ổn định khi tải nặng tức thời.", "Exceeding hardware limits may cause sudden shutdowns or instability during load spikes.", "超过硬件限制可能导致瞬时重负载下系统断电或不稳定。"),
        ["cm_cap_CPUCrossLoadingPowerLimit"] = ("Giới hạn công suất thời gian dài (Khi cả CPU và GPU chịu tải lớn)", "CPU Cross-Loading Power Limit", "双烤 CPU 长时功耗限制"),
        ["cm_cap_CPUCrossLoadingPowerLimit_d"] = ("Giới hạn sức mạnh CPU trong khối lượng công việc kết hợp để tối ưu nhiệt và điện năng cho GPU.", "Caps CPU power under combined CPU+GPU load to preserve thermal/power headroom for GPU.", "在 CPU+GPU 同时满载时限制 CPU 功耗，为显卡留出散热与供电余量。"),
        ["cm_cap_CPUTemperatureLimit"] = ("Giới hạn nhiệt độ CPU", "CPU Temperature Limit", "CPU 温度墙"),
        ["cm_cap_CPUTemperatureLimit_d"] = ("Nhiệt độ tối đa CPU có thể đạt trước khi giảm xung và giảm điện năng tiêu thụ.", "Maximum CPU temperature before throttling.", "CPU 降频前的最高允许温度。"),
        ["cm_cap_CPUTemperatureLimit_w"] = ("Ngưỡng nhiệt độ cao hơn làm tăng ứng suất nhiệt và tiếng ồn của quạt.", "Higher temperature targets increase thermal stress and fan noise.", "更高的温度上限会增加热压力和风扇噪音。"),
        ["cm_cap_APUsPPTPowerLimit"] = ("Giới hạn APU sPPT", "APU sPPT Power Limit", "APU sPPT 功耗限制"),
        ["cm_cap_APUsPPTPowerLimit_d"] = ("Giới hạn công suất ngắn hạn dành cho APU AMD.", "Short-term Package Power Tracking limit for AMD APUs.", "AMD APU 短时封装功耗上限。"),
        ["cm_cap_CPUPL1Tau"] = ("Thời gian duy trì PL1 (Tau)", "CPU PL1 Tau", "CPU PL1 时间窗口 (Tau)"),
        ["cm_cap_CPUPL1Tau_d"] = ("Thời lượng CPU duy trì mức công suất ngắn hạn trước khi hạ về PL1.", "Duration CPU holds PL2 boost before stepping down to PL1.", "CPU 维持短时睿频功耗的时间长度。"),
        ["cm_cap_GPUPowerBoost"] = ("Tăng tốc năng động", "GPU Dynamic Boost", "GPU 动态加速功耗"),
        ["cm_cap_GPUPowerBoost_d"] = ("Lượng điện năng GPU có thể sử dụng thêm vượt mức công suất tối đa tùy thuộc vào CPU.", "Extra dynamic power the GPU can borrow depending on CPU load.", "根据 CPU 负载动态分配给显卡的额外功耗。"),
        ["cm_cap_GPUConfigurableTGP"] = ("TDP tùy chỉnh cho GPU", "GPU Configurable TGP (cTGP)", "GPU 可配置功耗 (cTGP)"),
        ["cm_cap_GPUConfigurableTGP_d"] = ("Lượng điện năng GPU có thể sử dụng vượt mức công suất cơ bản.", "Configurable graphics power above base TGP.", "显卡在基础功耗之上可调配的目标功耗。"),
        ["cm_cap_GPUTemperatureLimit"] = ("Giới hạn nhiệt độ GPU", "GPU Temperature Limit", "GPU 温度墙"),
        ["cm_cap_GPUTemperatureLimit_d"] = ("Nhiệt độ tối đa GPU có thể đạt trước khi giảm xung và giảm điện năng tiêu thụ.", "Maximum GPU temperature before throttling.", "GPU 降频前的最高允许温度。"),
        ["cm_cap_GPUTemperatureLimit_w"] = ("Giới hạn nhiệt độ cao hơn sẽ làm tăng áp lực nhiệt lên bộ xử lý đồ họa.", "Higher temperature targets increase thermal stress on the GPU.", "更高的温度上限会增加显卡热压力。"),
        ["cm_cap_GPUTotalPowerAcOffset"] = ("Công suất tối đa khi có nguồn điện AC", "Total AC Power Target Offset", "AC 电源总功耗上限偏移"),
        ["cm_cap_GPUTotalPowerAcOffset_d"] = ("Điểm kích hoạt việc chia sẻ công suất tối đa giữa CPU và GPU.", "Controls total shared CPU+GPU power budget when plugged into AC.", "控制接通电源时 CPU 与 GPU 共享总功耗的目标上限。"),
        ["cm_cap_GPUToCPUDynamicBoost"] = ("Công suất Dynamic Boost nhường từ GPU sang CPU", "GPU-to-CPU Dynamic Boost", "GPU 向 CPU 让渡动态功耗"),
        ["cm_cap_GPUToCPUDynamicBoost_d"] = ("Công suất bổ sung tối đa đưa từ GPU sang CPU khi tải CPU cao. Đặt 0 W để giữ mát và ưu tiên GPU.", "Extra power redirected from GPU to CPU under heavy CPU load. Set 0 W to prioritize GPU.", "CPU 重负载时从显卡调配至 CPU 的额外功耗，设为 0 W 可降低发热。"),
        ["cm_save_ok"] = ("Đã lưu thiết lập Chế độ Tùy chỉnh.", "Custom mode preset saved.", "已保存自定义模式预设。"),
        ["cm_apply_ok"] = ("Đã lưu và áp dụng Chế độ Tùy chỉnh xuống phần cứng.", "Custom mode saved and applied to hardware.", "已保存并应用自定义模式至硬件。"),

        // v1.1 Dashboard Specs & First-Run Restore Point
        ["dash_specs_title"] = ("Thông tin Phần cứng", "System Specifications", "系统硬件信息"),
        ["dash_rp_banner_title"] = ("Khuyến nghị sao lưu trước khi tối ưu", "Backup Recommended Before First Tweak", "首次优化前建议创建还原点"),
        ["dash_rp_banner_msg"] = ("Chưa có điểm khôi phục nào được tạo qua WinTune. Hãy tạo System Restore Point để luôn an toàn hoàn tác.", "No restore point has been created via WinTune yet. Create one now for safe recovery.", "尚未通过 WinTune 创建系统还原点。建议先创建还原点以便随时回滚。"),
        ["dash_rp_create_now"] = ("Tạo Restore Point ngay", "Create Restore Point", "立即创建还原点"),

        // v1.1 Scheduled Tasks Tab
        ["ss_tab_tasks"] = ("Tác vụ nền (Tasks)", "Scheduled Tasks", "计划任务"),

        // v1.1 Tweak Categories
        ["tw_cat_all"] = ("Tất cả (21)", "All (21)", "全部 (21)"),
        ["tw_cat_perf"] = ("Hiệu năng", "Performance", "性能优化"),
        ["tw_cat_privacy"] = ("Quyền riêng tư", "Privacy", "隐私保护"),
        ["tw_cat_ux"] = ("Win11 & Explorer", "Win11 & UX", "界面与体验"),
        ["tw_cat_power"] = ("Nguồn & GPU", "Power & GPU", "电源与显卡"),

        // v1.1 Bloatware Page
        ["bw_title"] = ("Gỡ Bloatware (AppX / Store Apps)", "Bloatware Remover (AppX)", "预装应用清理 (AppX)"),
        ["bw_subtitle"] = ("Gỡ chọn lọc các ứng dụng cài sẵn không cần thiết. Các gói cốt lõi Windows (Store, Terminal, Defender, WebView2...) được khóa bảo vệ.", "Selectively remove pre-installed apps. Core Windows packages (Store, Terminal, Defender, WebView2...) are protected.", "选择性卸载不需要的预装应用。商店、终端、Defender、WebView2 等核心组件受白名单保护。"),
        ["bw_search_ph"] = ("Tìm tên ứng dụng hoặc gói AppX...", "Search app name or package...", "搜索应用名称或包名..."),
        ["bw_only_bloat"] = ("Chỉ hiện bloatware đề xuất", "Recommended bloatware only", "仅显示推荐清理项"),
        ["bw_uninstall"] = ("Gỡ cài đặt", "Uninstall", "卸载"),
        ["bw_confirm_title"] = ("Xác nhận gỡ ứng dụng", "Confirm Uninstall", "确认卸载应用"),
        ["bw_confirm_cancel"] = ("Hủy", "Cancel", "取消"),
        ["bw_empty"] = ("Không tìm thấy ứng dụng khớp bộ lọc.", "No matching packages found.", "未找到匹配的应用。"),

        // v1.1 Laptop & OEM Hardware Page
        ["hw_title"] = ("Laptop & Điều khiển OEM", "Laptop & OEM Hardware", "笔记本与 OEM 控制"),
        ["hw_subtitle"] = ("Điều chỉnh tần số quét màn hình (mọi hãng) và điều khiển trực tiếp Lenovo Legion/LOQ & ASUS ROG/TUF không cần Vantage/Armoury Crate.", "Universal display refresh rate switcher plus native Lenovo Legion/LOQ and ASUS ROG/TUF controls without bloated vendor apps.", "通用屏幕刷新率切换，以及免 Vantage/奥创的联想拯救者与华硕 ROG/TUF 原生硬件控制。"),
        ["hw_display_title"] = ("Tần số quét màn hình (Mọi laptop)", "Display Refresh Rate (Universal)", "屏幕刷新率（全品牌通用）"),
        ["hw_lenovo_title"] = ("Lenovo Legion / LOQ (Native EnergyDrv & WMI)", "Lenovo Legion / LOQ (Native Control)", "联想 Legion / LOQ（原生控制）"),
        ["hw_lenovo_bat"] = ("Chế độ sạc pin (Conservation / Rapid)", "Battery Charge Mode", "电池充电模式"),
        ["hw_lenovo_normal"] = ("Bình thường (100%)", "Normal (100%)", "标准 (100%)"),
        ["hw_lenovo_cons"] = ("Bảo vệ pin (~80%)", "Conservation (~80%)", "养护模式 (~80%)"),
        ["hw_lenovo_rapid"] = ("Sạc nhanh (Rapid)", "Rapid Charge", "快充模式"),
        ["hw_lenovo_thermal"] = ("Chế độ nhiệt & Quạt (Fn+Q)", "Thermal Mode (Fn+Q)", "性能/散热模式 (Fn+Q)"),
        ["hw_quiet"] = ("Yên tĩnh (Quiet)", "Quiet", "安静"),
        ["hw_balanced"] = ("Cân bằng (Balanced)", "Balanced", "平衡"),
        ["hw_performance"] = ("Hiệu năng (Performance)", "Performance", "野兽/性能"),
        ["hw_overdrive"] = ("Panel Overdrive (giảm ghosting)", "Panel Overdrive", "屏幕超频响应 (Overdrive)"),
        ["hw_asus_title"] = ("ASUS ROG / TUF (Native ATKACPI)", "ASUS ROG / TUF (Native Control)", "华硕 ROG / TUF（原生控制）"),
        ["hw_asus_bat_limit"] = ("Giới hạn sạc pin (%)", "Battery Charge Limit (%)", "电池充电上限 (%)"),
        ["hw_asus_apply_limit"] = ("Áp dụng giới hạn", "Apply Limit", "应用上限"),
        ["hw_asus_perf"] = ("Chế độ hiệu năng (ATKACPI)", "Performance Mode", "性能模式"),
        ["hw_asus_turbo"] = ("Turbo", "Turbo", "增强 (Turbo)"),
        ["hw_asus_silent"] = ("Silent", "Silent", "静音 (Silent)"),
        ["hw_asus_eco"] = ("GPU Eco Mode (Tắt GPU rời)", "GPU Eco Mode (Disable dGPU)", "核显省电模式 (Eco)"),
        ["hw_hub_title"] = ("OEM Alternative Hub (Cài nhanh qua winget)", "OEM Alternative Hub (One-Click Install)", "开源替代工具中心 (winget 一键安装)"),
        ["hw_hub_sub"] = ("Cần chỉnh RGB bàn phím, Custom Fan Curve, Undervolt hoặc MUX Switch? Cài bản mã nguồn mở chính chủ chỉ với 1 click.", "Need per-key RGB, custom fan curves, undervolting, or MUX Switch? Install trusted open-source tools in one click.", "需要键盘 RGB、自定义风扇曲线、降压或独显直连？一键安装开源官方替代工具。"),
        ["hw_install_btn"] = ("Cài qua winget", "Install via winget", "通过 winget 安装"),
        ["hw_not_supported"] = ("Không khả dụng trên máy này", "Not supported on this device", "当前设备不支持"),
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
            ("DisableWindowsTelemetry", AppLanguage.En) => "Disable Windows Diagnostic Telemetry",
            ("DisableWindowsTelemetry", AppLanguage.ZhCn) => "禁用 Windows 诊断遥测",
            ("DisableAdvertisingId", AppLanguage.En) => "Disable Windows Advertising ID",
            ("DisableAdvertisingId", AppLanguage.ZhCn) => "禁用 Windows 广告 ID",
            ("DisableActivityHistory", AppLanguage.En) => "Disable Activity History (Timeline)",
            ("DisableActivityHistory", AppLanguage.ZhCn) => "禁用活动历史记录",
            ("DisableBingStartSearch", AppLanguage.En) => "Disable Bing Web Search in Start Menu",
            ("DisableBingStartSearch", AppLanguage.ZhCn) => "禁用开始菜单 Bing 网页搜索",
            ("DisableWindowsTips", AppLanguage.En) => "Disable Windows Tips & App Suggestions",
            ("DisableWindowsTips", AppLanguage.ZhCn) => "关闭系统技巧与广告推荐",
            ("DisableWidgets", AppLanguage.En) => "Disable Taskbar Widgets",
            ("DisableWidgets", AppLanguage.ZhCn) => "禁用任务栏小组件",
            ("ShowFileExtensions", AppLanguage.En) => "Always Show File Extensions",
            ("ShowFileExtensions", AppLanguage.ZhCn) => "始终显示文件扩展名",
            ("ShowHiddenFiles", AppLanguage.En) => "Show Hidden Files & Folders",
            ("ShowHiddenFiles", AppLanguage.ZhCn) => "显示隐藏的文件和文件夹",
            ("ExplorerOpenThisPc", AppLanguage.En) => "Open File Explorer to This PC",
            ("ExplorerOpenThisPc", AppLanguage.ZhCn) => "资源管理器默认打开此电脑",
            ("ClassicContextMenu", AppLanguage.En) => "Classic Right-Click Menu (Windows 11)",
            ("ClassicContextMenu", AppLanguage.ZhCn) => "恢复 Windows 10 经典右键菜单",
            ("DisableLockScreenAds", AppLanguage.En) => "Disable Lock Screen Tips & Ads",
            ("DisableLockScreenAds", AppLanguage.ZhCn) => "关闭锁屏界面推荐与广告",
            ("DisableHibernate", AppLanguage.En) => "Disable Hibernation (hiberfil.sys)",
            ("DisableHibernate", AppLanguage.ZhCn) => "关闭休眠功能释放 C 盘空间",
            ("DisableUsbSelectiveSuspend", AppLanguage.En) => "Disable USB Selective Suspend",
            ("DisableUsbSelectiveSuspend", AppLanguage.ZhCn) => "禁用 USB 选择性暂停",
            ("DisableAmdUlps", AppLanguage.En) => "Disable AMD ULPS (Ultra Low Power State)",
            ("DisableAmdUlps", AppLanguage.ZhCn) => "禁用 AMD 显卡 ULPS 省电状态",
            _ => viFallback
        };
    }

    public static string TranslateTweakDesc(string id, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (id, _current) switch
        {
            ("MenuShowDelay", AppLanguage.En) => "Reduces submenu opening delay to 80 ms for snappier desktop responsiveness.",
            ("MenuShowDelay", AppLanguage.ZhCn) => "将子菜单弹出延迟降至 80 毫秒，让桌面响应更跟手。",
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
            ("DisableWindowsTelemetry", AppLanguage.En) => "Sets AllowTelemetry=0 policy to restrict background Windows diagnostic data.",
            ("DisableWindowsTelemetry", AppLanguage.ZhCn) => "设置 AllowTelemetry=0 策略以限制系统后台诊断数据上传。",
            ("DisableAdvertisingId", AppLanguage.En) => "Prevents apps from using your advertising ID for cross-app tracking.",
            ("DisableAdvertisingId", AppLanguage.ZhCn) => "阻止应用使用广告 ID 跨应用追踪您的使用行为。",
            ("DisableActivityHistory", AppLanguage.En) => "Stops Windows from collecting and syncing app/file activity history.",
            ("DisableActivityHistory", AppLanguage.ZhCn) => "停止系统收集和同步您的应用与文件活动历史。",
            ("DisableBingStartSearch", AppLanguage.En) => "Keeps Start Menu search local-only and noticeably faster.",
            ("DisableBingStartSearch", AppLanguage.ZhCn) => "屏蔽开始菜单网页搜索建议，仅检索本地文件，速度更快。",
            ("DisableWindowsTips", AppLanguage.En) => "Stops promotional app suggestions and tips inside Windows.",
            ("DisableWindowsTips", AppLanguage.ZhCn) => "关闭系统内置的推广通知与建议。",
            ("DisableWidgets", AppLanguage.En) => "Hides Taskbar Widgets and prevents its background WebView2 process from running.",
            ("DisableWidgets", AppLanguage.ZhCn) => "隐藏任务栏小组件并停止后台 WebView2 进程占用内存。",
            ("ShowFileExtensions", AppLanguage.En) => "Shows .exe, .bat, .pdf extensions clearly to avoid spoofed files.",
            ("ShowFileExtensions", AppLanguage.ZhCn) => "完整显示文件后缀名，防止误运行伪装文件。",
            ("ShowHiddenFiles", AppLanguage.En) => "Displays hidden folders like AppData inside File Explorer.",
            ("ShowHiddenFiles", AppLanguage.ZhCn) => "在资源管理器中显示 AppData 等隐藏文件夹。",
            ("ExplorerOpenThisPc", AppLanguage.En) => "Opens File Explorer directly to drives instead of the slower Home page.",
            ("ExplorerOpenThisPc", AppLanguage.ZhCn) => "打开资源管理器时直接进入“此电脑”磁盘列表。",
            ("ClassicContextMenu", AppLanguage.En) => "Restores the full right-click context menu immediately (requires Explorer restart/reboot).",
            ("ClassicContextMenu", AppLanguage.ZhCn) => "直接显示完整右键菜单，无需再点击“显示更多选项”（需重启资源管理器）。",
            ("DisableLockScreenAds", AppLanguage.En) => "Removes tips and promotional overlays on Windows Spotlight Lock Screen.",
            ("DisableLockScreenAds", AppLanguage.ZhCn) => "去除锁屏聚焦界面上的推广提示与文字。",
            ("DisableHibernate", AppLanguage.En) => "Turns off hibernation to reclaim several GB on C: (ideal for SSD laptops).",
            ("DisableHibernate", AppLanguage.ZhCn) => "关闭休眠以释放数 GB 系统盘空间（适合固态硬盘笔记本）。",
            ("DisableUsbSelectiveSuspend", AppLanguage.En) => "Prevents Windows from sleeping USB ports (fixes wireless mouse/headset dropouts).",
            ("DisableUsbSelectiveSuspend", AppLanguage.ZhCn) => "防止系统自动关闭 USB 供电，解决无线键鼠/耳机断连问题。",
            ("DisableAmdUlps", AppLanguage.En) => "Reduces stutter when waking discrete AMD GPUs on laptops (requires reboot).",
            ("DisableAmdUlps", AppLanguage.ZhCn) => "减少 AMD 独显唤醒时的卡顿现象（需管理员权限并重启）。",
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

    public static string TranslateCleanerDesc(string category, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (category, _current) switch
        {
            ("WindowsTemp", AppLanguage.En) => "User and system temporary files, safe to delete.",
            ("WindowsTemp", AppLanguage.ZhCn) => "用户与系统临时文件，可安全清理。",
            ("WindowsUpdateCache", AppLanguage.En) => "Downloaded Windows Update packages; Windows will re-download if needed.",
            ("WindowsUpdateCache", AppLanguage.ZhCn) => "已下载的 Windows 更新缓存，需要时系统会重新下载。",
            ("DirectXShaderCache", AppLanguage.En) => "Compiled DirectX shaders; automatically regenerated when games/apps run.",
            ("DirectXShaderCache", AppLanguage.ZhCn) => "已编译的 DirectX 着色器缓存，运行游戏或应用时会自动重建。",
            ("BrowserCache", AppLanguage.En) => "Cached files for Chrome, Edge, and Firefox; does not touch passwords or history.",
            ("BrowserCache", AppLanguage.ZhCn) => "Chrome、Edge、Firefox 网页缓存，不会清除密码或历史记录。",
            ("RecycleBin", AppLanguage.En) => "Files in the Recycle Bin will be permanently deleted.",
            ("RecycleBin", AppLanguage.ZhCn) => "回收站中的文件将被永久删除。",
            ("CrashDumpsLogs", AppLanguage.En) => "Crash dumps and old error logs, only useful for debugging.",
            ("CrashDumpsLogs", AppLanguage.ZhCn) => "崩溃转储与旧系统错误日志，仅在排查故障时有用。",
            _ => viFallback
        };
    }

    public static string TranslateBrowserWarning(string? warning)
    {
        if (string.IsNullOrWhiteSpace(warning) || _current == AppLanguage.Vi)
        {
            return warning ?? string.Empty;
        }
        const string prefix = "Trình duyệt đang chạy: ";
        const string suffix = ". Hãy đóng trình duyệt trước khi dọn để tránh tệp bị khóa.";
        if (warning.StartsWith(prefix, StringComparison.Ordinal))
        {
            string browsers = warning.Substring(prefix.Length);
            if (browsers.EndsWith(suffix, StringComparison.Ordinal))
            {
                browsers = browsers.Substring(0, browsers.Length - suffix.Length);
            }
            return _current == AppLanguage.En
                ? $"Running browsers: {browsers}. Close them before cleaning to avoid locked files."
                : $"正在运行的浏览器：{browsers}。清理前请先关闭以避免文件被占用。";
        }
        return warning;
    }

    public static string TranslateStartupImpact(string note)
    {
        if (_current == AppLanguage.Vi) return note;
        return (note.Trim(), _current) switch
        {
            ("Thành phần bảo mật, driver hoặc âm thanh; chỉ tắt khi bạn hiểu rõ.", AppLanguage.En)
                => "Security, driver, or audio component; disable only if you know what it does.",
            ("Thành phần bảo mật, driver hoặc âm thanh; chỉ tắt khi bạn hiểu rõ.", AppLanguage.ZhCn)
                => "安全、驱动或音频相关组件；请仅在明确用途时关闭。",
            ("Ứng dụng người dùng hiện tại; tắt giúp đăng nhập nhanh hơn.", AppLanguage.En)
                => "Current-user startup app; disabling speeds up Windows sign-in.",
            ("Ứng dụng người dùng hiện tại; tắt giúp đăng nhập nhanh hơn.", AppLanguage.ZhCn)
                => "当前用户启动项；禁用可加快系统登录速度。",
            ("Phím tắt trong thư mục Startup; có thể bật lại bất kỳ lúc nào.", AppLanguage.En)
                => "Shortcut in Startup folder; can be re-enabled anytime.",
            ("Phím tắt trong thư mục Startup; có thể bật lại bất kỳ lúc nào.", AppLanguage.ZhCn)
                => "启动文件夹快捷方式；可随时重新启用。",
            ("Áp dụng cho mọi tài khoản trên máy; cần quyền Administrator.", AppLanguage.En)
                => "Applies to all users on this PC; requires Administrator privileges.",
            ("Áp dụng cho mọi tài khoản trên máy; cần quyền Administrator.", AppLanguage.ZhCn)
                => "应用于所有系统账户；需要管理员权限。",
            ("Tác vụ lập lịch khi khởi động; tắt có thể ảnh hưởng cập nhật hoặc đồng bộ app.", AppLanguage.En)
                => "Scheduled startup task; disabling may affect background updates or app sync.",
            ("Tác vụ lập lịch khi khởi động; tắt có thể ảnh hưởng cập nhật hoặc đồng bộ app.", AppLanguage.ZhCn)
                => "开机计划任务；禁用可能会影响应用更新或后台同步。",
            _ => note
        };
    }

    public static string TranslateServiceDesc(string serviceName, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (serviceName, _current) switch
        {
            ("DiagTrack", AppLanguage.En) => "Collects and sends Windows telemetry to Microsoft. Disabling reduces background I/O.",
            ("DiagTrack", AppLanguage.ZhCn) => "收集并向微软发送诊断遥测数据，禁用可减少后台占用。",
            ("dmwappushservice", AppLanguage.En) => "WAP Push telemetry message routing; unnecessary on most personal PCs.",
            ("dmwappushservice", AppLanguage.ZhCn) => "WAP 推送遥测路由服务，绝大多数个人电脑无需开启。",
            ("Fax", AppLanguage.En) => "Send and receive faxes; unnecessary without a fax modem.",
            ("Fax", AppLanguage.ZhCn) => "传真收发服务，无需使用传真机时可关闭。",
            ("MapsBroker", AppLanguage.En) => "Downloads and updates offline maps for the Maps app.",
            ("MapsBroker", AppLanguage.ZhCn) => "为地图应用下载和更新离线地图。",
            ("RetailDemo", AppLanguage.En) => "Retail store demo mode; useless on personal devices.",
            ("RetailDemo", AppLanguage.ZhCn) => "零售商店演示模式，个人电脑无用。",
            ("XboxGipSvc", AppLanguage.En) => "Xbox accessory support; disable if you don't use Xbox controllers.",
            ("XboxGipSvc", AppLanguage.ZhCn) => "Xbox 配件支持服务；不使用 Xbox 手柄时可禁用。",
            ("XblAuthManager", AppLanguage.En) => "Xbox Live authentication; disable if you don't play Xbox/Game Pass games.",
            ("XblAuthManager", AppLanguage.ZhCn) => "Xbox Live 身份验证；不玩 Xbox/Game Pass 游戏时可禁用。",
            ("XblGameSave", AppLanguage.En) => "Syncs Xbox Live game saves to the cloud.",
            ("XblGameSave", AppLanguage.ZhCn) => "将 Xbox Live 游戏存档同步至云端。",
            ("XboxNetApiSvc", AppLanguage.En) => "Xbox Live multiplayer networking; disable if not playing Xbox games online.",
            ("XboxNetApiSvc", AppLanguage.ZhCn) => "Xbox Live 联机网络服务；不联机时可禁用。",
            ("WMPNetworkSvc", AppLanguage.En) => "Shares Windows Media Player libraries over the local network.",
            ("WMPNetworkSvc", AppLanguage.ZhCn) => "在局域网共享 Windows Media Player 媒体库。",
            ("RemoteRegistry", AppLanguage.En) => "Allows remote Registry edits; recommended to disable for better security.",
            ("RemoteRegistry", AppLanguage.ZhCn) => "允许远程修改注册表，建议禁用以提升安全性。",
            ("WerSvc", AppLanguage.En) => "Windows Error Reporting service sending crash data to Microsoft.",
            ("WerSvc", AppLanguage.ZhCn) => "Windows 错误报告服务。",
            ("wisvc", AppLanguage.En) => "Windows Insider Program service; unnecessary on release builds.",
            ("wisvc", AppLanguage.ZhCn) => "Windows 预览体验计划服务，非预览版系统无需开启。",
            ("TrkWks", AppLanguage.En) => "Tracks NTFS file links across networked PCs; rarely needed on personal machines.",
            ("TrkWks", AppLanguage.ZhCn) => "跟踪局域网内 NTFS 文件链接，个人电脑很少用到。",
            ("lfsvc", AppLanguage.En) => "Geolocation service; disabling breaks location in Maps, Weather, and Find My Device.",
            ("lfsvc", AppLanguage.ZhCn) => "地理位置服务；禁用后地图、天气和查找设备将无法定位。",
            ("PhoneSvc", AppLanguage.En) => "Manages telephony state for Phone Link and PC calling.",
            ("PhoneSvc", AppLanguage.ZhCn) => "管理手机连接与 PC 通话状态。",
            ("SysMain", AppLanguage.En) => "Superfetch preloads frequent apps into RAM; disabling saves background I/O on HDD.",
            ("SysMain", AppLanguage.ZhCn) => "Superfetch 预加载常用应用到内存；关闭可降低磁盘后台读写。",
            ("Spooler", AppLanguage.En) => "Print Spooler; disabling prevents physical printing and Print to PDF.",
            ("Spooler", AppLanguage.ZhCn) => "打印后台处理程序；禁用后将无法打印或导出 PDF。",
            ("WSearch", AppLanguage.En) => "Windows Search indexer; disabling cuts background I/O but slows Start/Explorer search.",
            ("WSearch", AppLanguage.ZhCn) => "Windows 搜索索引；禁用可降盘耗，但文件与开始菜单搜索会变慢。",
            ("stisvc", AppLanguage.En) => "Windows Image Acquisition (scanners/cameras); disable if no scanner is connected.",
            ("stisvc", AppLanguage.ZhCn) => "扫描仪和相机图像采集服务。",
            ("DPS", AppLanguage.En) => "Diagnostic Policy Service; disabling turns off built-in Windows Troubleshooters.",
            ("DPS", AppLanguage.ZhCn) => "诊断策略服务；禁用将停用系统自带疑难解答。",
            ("TermService", AppLanguage.En) => "Remote Desktop Services (Pro/Enterprise); disable if not using Remote Desktop.",
            ("TermService", AppLanguage.ZhCn) => "远程桌面服务（专业版/企业版）；不使用远程桌面可禁用。",
            ("bthserv", AppLanguage.En) => "Bluetooth Support Service; disabling disconnects Bluetooth mice, keyboards, and audio.",
            ("bthserv", AppLanguage.ZhCn) => "蓝牙支持服务；禁用会断开所有蓝牙键鼠与耳机连接。",
            ("WbioSrvc", AppLanguage.En) => "Windows Biometric Service; disabling turns off Windows Hello fingerprint/face sign-in.",
            ("WbioSrvc", AppLanguage.ZhCn) => "生物识别服务；禁用后将无法使用指纹或人脸解锁 Windows。",
            _ => viFallback
        };
    }

    public static string TranslateHealthText(string text)
    {
        if (_current == AppLanguage.Vi || string.IsNullOrWhiteSpace(text)) return text;

        // Exact matches from core/health.rs
        switch (text.Trim())
        {
            case "Không đọc được tổng dung lượng RAM.":
                return _current == AppLanguage.En ? "Unable to read total system RAM." : "无法读取系统总内存。";
            case "Chạy lại Quick Scan với quyền phù hợp để đọc thông số RAM.":
                return _current == AppLanguage.En ? "Re-run Quick Scan with appropriate privileges to read RAM info." : "请以合适权限重新运行快速扫描以读取内存信息。";
            case "Dùng RAM Optimizer để dọn Working Set/Standby List và đóng ứng dụng nặng không dùng.":
                return _current == AppLanguage.En ? "Use RAM Optimizer to trim Working Set/Standby List and close unused heavy apps." : "使用内存优化清理工作集/备用列表并关闭不用的高占用程序。";
            case "Chạy Junk & Cache Cleaner (xem trước bằng Dry-run) để giải phóng dung lượng.":
                return _current == AppLanguage.En ? "Run Junk Cleaner (with Dry-Run preview) to free up disk space." : "运行垃圾清理（支持预扫描预览）以释放磁盘空间。";
            case "Tắt bớt ứng dụng không cần thiết trong Startup Manager để khởi động nhanh hơn.":
                return _current == AppLanguage.En ? "Disable unnecessary startup apps in Startup & Services for faster boot." : "在启动与服务中禁用不必要的开机自启项以加快开机速度。";
            case "Chuyển sang Balanced hoặc High Performance khi cắm sạc để máy mượt hơn.":
                return _current == AppLanguage.En ? "Switch to Balanced or High Performance while plugged in for smoother performance." : "插电时建议切换至“平衡”或“高性能”电源计划以提升流畅度。";
            case "Cân nhắc dùng High Performance/Ultimate Performance khi cần hiệu năng cao.":
                return _current == AppLanguage.En ? "Consider High Performance / Ultimate Performance when maximum speed is needed." : "需要极致性能时可切换至“高性能”或“卓越性能”。";
        }

        var mRam = Regex.Match(text, @"^RAM trống thấp: chỉ còn ([0-9.,]+)% khả dụng\.$");
        if (mRam.Success)
        {
            string pct = mRam.Groups[1].Value;
            return _current == AppLanguage.En
                ? $"Low free memory: only {pct}% available."
                : $"可用内存偏低：仅剩 {pct}% 可用。";
        }

        var mJunk = Regex.Match(text, @"^Có khoảng ([0-9.,]+) GB file rác/cache có thể dọn\.$");
        if (mJunk.Success)
        {
            string gb = mJunk.Groups[1].Value;
            return _current == AppLanguage.En
                ? $"Approximately {gb} GB of junk/cache files can be cleaned."
                : $"检测到约 {gb} GB 垃圾/缓存文件可清理。";
        }

        var mStartup = Regex.Match(text, @"^Có (\d+) ứng dụng khởi động cùng Windows\.$");
        if (mStartup.Success)
        {
            string n = mStartup.Groups[1].Value;
            return _current == AppLanguage.En
                ? $"{n} applications are configured to run at Windows startup."
                : $"当前有 {n} 个应用随 Windows 开机自启。";
        }

        var mSaver = Regex.Match(text, @"^Đang dùng gói nguồn tiết kiệm điện \((.+)\)\.$");
        if (mSaver.Success)
        {
            string plan = mSaver.Groups[1].Value;
            return _current == AppLanguage.En
                ? $"Using Power Saver plan ({plan})."
                : $"当前正在使用节能电源计划 ({plan})。";
        }

        var mPlan = Regex.Match(text, @"^Gói nguồn hiện tại chưa tối ưu hiệu năng \((.+)\)\.$");
        if (mPlan.Success)
        {
            string plan = mPlan.Groups[1].Value;
            if (plan == "không xác định") plan = _current == AppLanguage.En ? "unknown" : "未知";
            return _current == AppLanguage.En
                ? $"Current power plan is not tuned for peak performance ({plan})."
                : $"当前电源计划未针对高性能优化 ({plan})。";
        }

        return text;
    }

    public static string TranslateSessionTitle(string title)
    {
        if (_current == AppLanguage.Vi || string.IsNullOrWhiteSpace(title)) return title;

        if (title.StartsWith("Dịch vụ: ", StringComparison.Ordinal))
        {
            string name = title.Substring("Dịch vụ: ".Length);
            return _current == AppLanguage.En ? $"Service: {name}" : $"服务：{name}";
        }
        if (title.StartsWith("Khởi động: ", StringComparison.Ordinal))
        {
            string name = title.Substring("Khởi động: ".Length);
            return _current == AppLanguage.En ? $"Startup: {name}" : $"启动项：{name}";
        }
        if (title.StartsWith("Tinh chỉnh: ", StringComparison.Ordinal))
        {
            string rawId = title.Substring("Tinh chỉnh: ".Length);
            string label = TranslateTweakName(rawId, rawId);
            return _current == AppLanguage.En ? $"Tweak: {label}" : $"系统调优：{label}";
        }
        if (title.StartsWith("GPU ưu tiên: ", StringComparison.Ordinal))
        {
            string app = title.Substring("GPU ưu tiên: ".Length);
            return _current == AppLanguage.En ? $"GPU Preference: {app}" : $"显卡偏好：{app}";
        }
        if (title.StartsWith("Xóa cấu hình GPU: ", StringComparison.Ordinal))
        {
            string app = title.Substring("Xóa cấu hình GPU: ".Length);
            return _current == AppLanguage.En ? $"Remove GPU Preference: {app}" : $"移除显卡偏好：{app}";
        }
        if (title.StartsWith("Preset: ", StringComparison.Ordinal))
        {
            if (title.Contains("Văn Phòng", StringComparison.Ordinal))
                return _current == AppLanguage.En ? "Preset: Office Laptop (Smooth + Cool)" : "预设：办公笔记本（流畅 + 低温）";
            if (title.Contains("Gaming", StringComparison.Ordinal))
                return _current == AppLanguage.En ? "Preset: Gaming / Heavy Multitasking" : "预设：游戏 / 重度多任务";
            if (title.Contains("Mặc định", StringComparison.Ordinal))
                return _current == AppLanguage.En ? "Preset: Windows Default" : "预设：Windows 默认设置";
        }
        if (title.StartsWith("Bloatware: ", StringComparison.Ordinal))
        {
            string name = title.Substring("Bloatware: ".Length);
            return _current == AppLanguage.En ? $"Bloatware: {name}" : $"卸载应用：{name}";
        }
        if (title.StartsWith("Tác vụ: ", StringComparison.Ordinal))
        {
            string name = title.Substring("Tác vụ: ".Length);
            return _current == AppLanguage.En ? $"Task: {name}" : $"计划任务：{name}";
        }
        return title;
    }

    public static string TranslateActionDesc(string desc)
    {
        if (_current == AppLanguage.Vi || string.IsNullOrWhiteSpace(desc)) return desc;

        var mSvc = Regex.Match(desc, @"^Đổi chế độ dịch vụ (.+?): (.+?) -> (.+)$");
        if (mSvc.Success)
        {
            string svc = mSvc.Groups[1].Value;
            string from = mSvc.Groups[2].Value;
            string to = mSvc.Groups[3].Value;
            return _current == AppLanguage.En
                ? $"Change service {svc}: {from} -> {to}"
                : $"更改服务 {svc} 启动模式：{from} -> {to}";
        }

        if (desc.StartsWith("Bật khởi động cùng Windows: ", StringComparison.Ordinal))
        {
            string name = desc.Substring("Bật khởi động cùng Windows: ".Length);
            return _current == AppLanguage.En ? $"Enable startup item: {name}" : $"启用开机启动项：{name}";
        }
        if (desc.StartsWith("Tắt khởi động cùng Windows: ", StringComparison.Ordinal))
        {
            string name = desc.Substring("Tắt khởi động cùng Windows: ".Length);
            return _current == AppLanguage.En ? $"Disable startup item: {name}" : $"禁用开机启动项：{name}";
        }

        var mPower = Regex.Match(desc, @"^Đổi Power Plan từ (.+?) sang (.+)$");
        if (mPower.Success)
        {
            return _current == AppLanguage.En
                ? $"Switch Power Plan from {mPower.Groups[1].Value} to {mPower.Groups[2].Value}"
                : $"切换电源计划：{mPower.Groups[1].Value} -> {mPower.Groups[2].Value}";
        }
        if (desc.StartsWith("Chuyển Power Plan sang ", StringComparison.Ordinal))
        {
            string guid = desc.Substring("Chuyển Power Plan sang ".Length);
            return _current == AppLanguage.En ? $"Switch Power Plan to {guid}" : $"切换电源计划至 {guid}";
        }

        var mTweak = Regex.Match(desc, @"^(.+?) \((Bật|Mặc định)\)$");
        if (mTweak.Success)
        {
            string viName = mTweak.Groups[1].Value;
            bool isOn = mTweak.Groups[2].Value == "Bật";
            string id = viName switch
            {
                "Tăng tốc độ mở Menu" => "MenuShowDelay",
                "Tắt hiệu ứng trong suốt (Transparency)" => "DisableTransparency",
                "Giảm hiệu ứng hoạt ảnh thừa" => "ReduceAnimations",
                "Tắt ứng dụng chạy nền không cần thiết" => "DisableBackgroundApps",
                "Tắt Game DVR / Quay nền" => "DisableGameDvr",
                "Bật Hardware-Accelerated GPU Scheduling (HAGS)" => "EnableHags",
                "Tắt NVIDIA Telemetry" => "DisableNvidiaTelemetry",
                "Tắt Windows Diagnostic Telemetry" => "DisableWindowsTelemetry",
                "Tắt Advertising ID" => "DisableAdvertisingId",
                "Tắt Activity History (Timeline)" => "DisableActivityHistory",
                "Tắt gợi ý tìm kiếm web Bing trong Start" => "DisableBingStartSearch",
                "Tắt mẹo & gợi ý quảng cáo Windows" => "DisableWindowsTips",
                "Tắt Widgets trên Taskbar" => "DisableWidgets",
                "Luôn hiện đuôi mở rộng tệp" => "ShowFileExtensions",
                "Hiện tệp và thư mục ẩn" => "ShowHiddenFiles",
                "Mở File Explorer thẳng vào This PC" => "ExplorerOpenThisPc",
                "Bật menu chuột phải cổ điển (Windows 11)" => "ClassicContextMenu",
                "Tắt gợi ý/quảng cáo màn hình khóa" => "DisableLockScreenAds",
                "Tắt Ngủ đông (Hibernate & hiberfil.sys)" => "DisableHibernate",
                "Tắt USB Selective Suspend" => "DisableUsbSelectiveSuspend",
                "Tắt AMD ULPS (Ultra Low Power State)" => "DisableAmdUlps",
                _ => string.Empty
            };
            string localizedName = string.IsNullOrEmpty(id) ? viName : TranslateTweakName(id, viName);
            string stateLabel = isOn ? T("applied_state") : T("default_state");
            return $"{localizedName} ({stateLabel})";
        }

        if (desc.StartsWith("Xóa cấu hình ưu tiên GPU của ", StringComparison.Ordinal))
        {
            string app = desc.Substring("Xóa cấu hình ưu tiên GPU của ".Length);
            return _current == AppLanguage.En ? $"Remove GPU preference for {app}" : $"移除 {app} 的显卡偏好";
        }

        var mGpu = Regex.Match(desc, @"^Ưu tiên GPU \((.+?)\) cho (.+)$");
        if (mGpu.Success)
        {
            return _current == AppLanguage.En
                ? $"Set GPU preference for {mGpu.Groups[2].Value}"
                : $"为 {mGpu.Groups[2].Value} 设置显卡偏好";
        }
        if (desc.StartsWith("Gỡ ứng dụng cài sẵn: ", StringComparison.Ordinal))
        {
            string name = desc.Substring("Gỡ ứng dụng cài sẵn: ".Length);
            return _current == AppLanguage.En ? $"Uninstall app: {name}" : $"卸载预装应用：{name}";
        }
        if (desc.StartsWith("Bật tác vụ lập lịch: ", StringComparison.Ordinal))
        {
            string name = desc.Substring("Bật tác vụ lập lịch: ".Length);
            return _current == AppLanguage.En ? $"Enable scheduled task: {name}" : $"启用计划任务：{name}";
        }
        if (desc.StartsWith("Tắt tác vụ lập lịch: ", StringComparison.Ordinal))
        {
            string name = desc.Substring("Tắt tác vụ lập lịch: ".Length);
            return _current == AppLanguage.En ? $"Disable scheduled task: {name}" : $"禁用计划任务：{name}";
        }

        return desc;
    }

    public static string TranslateAppxDesc(string name, bool isProtected, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        string? translated = (name.Trim().ToLowerInvariant(), _current) switch
        {
            ("clipchamp.clipchamp", AppLanguage.En) => "Pre-installed Microsoft basic video editor.",
            ("clipchamp.clipchamp", AppLanguage.ZhCn) => "微软预装的基础视频编辑器。",
            ("microsoft.bingnews", AppLanguage.En) => "Pre-installed MSN/Bing news reader app.",
            ("microsoft.bingnews", AppLanguage.ZhCn) => "预装的 MSN/Bing 新闻阅读应用。",
            ("microsoft.bingweather", AppLanguage.En) => "Pre-installed MSN weather forecast app.",
            ("microsoft.bingweather", AppLanguage.ZhCn) => "预装的 MSN 天气预报应用。",
            ("microsoft.bingfinance", AppLanguage.En) => "MSN finance and stock tracking app.",
            ("microsoft.bingfinance", AppLanguage.ZhCn) => "MSN 财经与股票追踪应用。",
            ("microsoft.bingsports", AppLanguage.En) => "MSN sports news app.",
            ("microsoft.bingsports", AppLanguage.ZhCn) => "MSN 体育新闻应用。",
            ("microsoft.microsoftsolitairecollection", AppLanguage.En) => "Solitaire card game collection with ads.",
            ("microsoft.microsoftsolitairecollection", AppLanguage.ZhCn) => "含广告的纸牌游戏合集。",
            ("microsoft.549981c3f5f10", AppLanguage.En) => "Legacy Cortana voice assistant (discontinued).",
            ("microsoft.549981c3f5f10", AppLanguage.ZhCn) => "已停止支持的旧版 Cortana 语音助手。",
            ("microsoft.gethelp", AppLanguage.En) => "Microsoft online support app.",
            ("microsoft.gethelp", AppLanguage.ZhCn) => "微软在线支持与帮助应用。",
            ("microsoft.getstarted", AppLanguage.En) => "Pre-installed Windows tips and onboarding app.",
            ("microsoft.getstarted", AppLanguage.ZhCn) => "预装的 Windows 使用技巧与入门应用。",
            ("microsoft.mixedreality.portal", AppLanguage.En) => "Windows Mixed Reality VR portal.",
            ("microsoft.mixedreality.portal", AppLanguage.ZhCn) => "Windows 混合现实门户应用。",
            ("microsoft.people", AppLanguage.En) => "Legacy Microsoft People contacts app.",
            ("microsoft.people", AppLanguage.ZhCn) => "旧版 Microsoft 人脉联系人应用。",
            ("microsoft.skypeapp", AppLanguage.En) => "Pre-installed Skype video calling app.",
            ("microsoft.skypeapp", AppLanguage.ZhCn) => "预装的 Skype 视频通话应用。",
            ("microsoft.windowsfeedbackhub", AppLanguage.En) => "Tool for sending feedback and diagnostics to Microsoft.",
            ("microsoft.windowsfeedbackhub", AppLanguage.ZhCn) => "向微软发送反馈与诊断信息的工具。",
            ("microsoft.microsoftofficehub", AppLanguage.En) => "Microsoft 365 web promotional hub.",
            ("microsoft.microsoftofficehub", AppLanguage.ZhCn) => "Microsoft 365 网页推广门户。",
            ("microsoft.todos", AppLanguage.En) => "Microsoft To Do task management app.",
            ("microsoft.todos", AppLanguage.ZhCn) => "Microsoft To Do 待办任务管理应用。",
            ("microsoft.powerautomatedesktop", AppLanguage.En) => "Power Automate workflow automation tool.",
            ("microsoft.powerautomatedesktop", AppLanguage.ZhCn) => "Power Automate 桌面流程自动化工具。",
            ("microsoftcorporationii.quickassist", AppLanguage.En) => "Quick Assist remote support tool.",
            ("microsoftcorporationii.quickassist", AppLanguage.ZhCn) => "快速助手远程支持工具。",
            ("microsoft.outlookforwindows", AppLanguage.En) => "New WebView2-based Outlook app.",
            ("microsoft.outlookforwindows", AppLanguage.ZhCn) => "基于 WebView2 的新版 Outlook 应用。",
            ("microsoft.windows.devhome", AppLanguage.En) => "Pre-installed Windows 11 developer dashboard.",
            ("microsoft.windows.devhome", AppLanguage.ZhCn) => "Windows 11 预装的开发者主页。",
            ("microsoft.yourphone", AppLanguage.En) => "Phone Link for connecting Android/iOS to PC.",
            ("microsoft.yourphone", AppLanguage.ZhCn) => "用于连接手机与电脑的“手机连接”应用。",
            ("microsoft.zunemusic", AppLanguage.En) => "Default Windows Media Player app.",
            ("microsoft.zunemusic", AppLanguage.ZhCn) => "默认 Windows 媒体播放器应用。",
            ("microsoft.zunevideo", AppLanguage.En) => "Microsoft Movies & TV app.",
            ("microsoft.zunevideo", AppLanguage.ZhCn) => "微软电影和电视应用。",
            ("microsoft.windowssoundrecorder", AppLanguage.En) => "Default Sound Recorder app.",
            ("microsoft.windowssoundrecorder", AppLanguage.ZhCn) => "默认录音机应用。",
            ("microsoft.gamingapp", AppLanguage.En) => "Xbox / PC Game Pass app.",
            ("microsoft.gamingapp", AppLanguage.ZhCn) => "Xbox / PC Game Pass 应用。",
            ("microsoft.xboxgamingoverlay", AppLanguage.En) => "Xbox Game Bar screen recording and performance overlay.",
            ("microsoft.xboxgamingoverlay", AppLanguage.ZhCn) => "Xbox Game Bar 录屏与性能覆盖层。",
            ("microsoft.xbox.tcui", AppLanguage.En) => "Xbox Live community UI component.",
            ("microsoft.xbox.tcui", AppLanguage.ZhCn) => "Xbox Live 社区界面组件。",
            ("microsoft.xboxspeechtotextoverlay", AppLanguage.En) => "In-game speech-to-text overlay for Xbox.",
            ("microsoft.xboxspeechtotextoverlay", AppLanguage.ZhCn) => "Xbox 游戏内语音转文字覆盖层。",
            ("microsoft.bingsearch", AppLanguage.En) => "Bing web search integration in Windows Search.",
            ("microsoft.bingsearch", AppLanguage.ZhCn) => "Windows 搜索中的 Bing 网页搜索集成。",
            ("microsoftwindows.client.webexperience", AppLanguage.En) => "Windows 11 Taskbar Widgets and news web experience pack.",
            ("microsoftwindows.client.webexperience", AppLanguage.ZhCn) => "Windows 11 任务栏小组件与新闻组件包。",
            ("microsoft.copilot", AppLanguage.En) => "Pre-installed Microsoft Copilot AI assistant app.",
            ("microsoft.copilot", AppLanguage.ZhCn) => "预装的 Microsoft Copilot AI 助手应用。",
            _ => null
        };
        if (translated is not null) return translated;
        if (isProtected)
        {
            return _current == AppLanguage.En
                ? "Protected Windows core system package."
                : "受保护的 Windows 核心系统组件包。";
        }
        return _current == AppLanguage.En
            ? "Installed Microsoft Store / UWP app."
            : "已安装的 Microsoft Store / UWP 应用。";
    }

    public static string TranslateTaskDesc(string taskName, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (taskName.Trim(), _current) switch
        {
            ("Microsoft Compatibility Appraiser", AppLanguage.En) => "Scans installed apps and sends compatibility/telemetry data to Microsoft.",
            ("Microsoft Compatibility Appraiser", AppLanguage.ZhCn) => "扫描已安装应用并向微软发送兼容性与遥测数据。",
            ("ProgramDataUpdater", AppLanguage.En) => "Collects application telemetry metadata from ProgramData.",
            ("ProgramDataUpdater", AppLanguage.ZhCn) => "收集 ProgramData 中的应用遥测元数据。",
            ("StartupAppTask", AppLanguage.En) => "Scans startup apps to send telemetry reports to Microsoft.",
            ("StartupAppTask", AppLanguage.ZhCn) => "扫描开机启动项并向微软发送遥测报告。",
            ("Consolidator", AppLanguage.En) => "Aggregates Customer Experience Improvement Program (CEIP) data.",
            ("Consolidator", AppLanguage.ZhCn) => "汇总客户体验改善计划 (CEIP) 数据。",
            ("UsbCeip", AppLanguage.En) => "Collects USB device statistics and sends them to Microsoft.",
            ("UsbCeip", AppLanguage.ZhCn) => "收集 USB 设备统计信息并发送至微软。",
            ("Proxy", AppLanguage.En) => "Uploads SQM/telemetry data generated after Autochk runs.",
            ("Proxy", AppLanguage.ZhCn) => "上传 Autochk 运行后产生的 SQM/遥测数据。",
            ("Microsoft-Windows-DiskDiagnosticDataCollector", AppLanguage.En) => "Sends disk diagnostic and S.M.A.R.T. reports to Microsoft.",
            ("Microsoft-Windows-DiskDiagnosticDataCollector", AppLanguage.ZhCn) => "向微软发送磁盘诊断与 S.M.A.R.T. 报告。",
            ("DmClient", AppLanguage.En) => "Periodically collects Windows SIUF/Feedback data.",
            ("DmClient", AppLanguage.ZhCn) => "定期收集 Windows SIUF/反馈数据。",
            ("DmClientOnScenarioDownload", AppLanguage.En) => "Downloads Microsoft feedback survey scenarios.",
            ("DmClientOnScenarioDownload", AppLanguage.ZhCn) => "下载微软反馈调查任务脚本。",
            ("QueueReporting", AppLanguage.En) => "Periodically uploads Windows crash and error reports to Microsoft.",
            ("QueueReporting", AppLanguage.ZhCn) => "定期将系统崩溃与错误报告上传至微软。",
            ("MapsToastTask", AppLanguage.En) => "Shows notifications for Windows Maps updates.",
            ("MapsToastTask", AppLanguage.ZhCn) => "显示 Windows 地图更新提示通知。",
            ("MapsUpdateTask", AppLanguage.En) => "Automatically downloads offline map updates even when unused.",
            ("MapsUpdateTask", AppLanguage.ZhCn) => "即使未使用地图也自动在后台下载离线地图更新。",
            ("AnalyzeSystem", AppLanguage.En) => "Runs background power efficiency diagnostics (uses minor idle CPU).",
            ("AnalyzeSystem", AppLanguage.ZhCn) => "在后台运行电源效率诊断（空闲时会占用少量 CPU）。",
            ("FamilySafetyMonitor", AppLanguage.En) => "Monitors Microsoft Family parental control settings.",
            ("FamilySafetyMonitor", AppLanguage.ZhCn) => "监控 Microsoft Family 家长控制功能状态。",
            _ => viFallback
        };
    }

    public static string TranslateOemToolDesc(string wingetId, string viFallback)
    {
        if (_current == AppLanguage.Vi) return viFallback;
        return (wingetId.Trim().ToLowerInvariant(), _current) switch
        {
            ("bartoszcichecki.lenovolegiontoolkit", AppLanguage.En) => "Full Lenovo Vantage replacement: keyboard RGB, custom power modes, MUX Switch, and fan curves.",
            ("bartoszcichecki.lenovolegiontoolkit", AppLanguage.ZhCn) => "完全替代 Lenovo Vantage：键盘 RGB、自定义电源模式、独显直连与风扇曲线。",
            ("seerge.g-helper", AppLanguage.En) => "Full Armoury Crate replacement: fan curves, undervolting, AniMe Matrix, RGB, and GPU Ultimate mode.",
            ("seerge.g-helper", AppLanguage.ZhCn) => "完全替代奥创 Armoury Crate：风扇曲线、降压、光显矩阵、RGB 与独显直连。",
            ("rem0o.fancontrol", AppLanguage.En) => "Fine-grained CPU/GPU sensor fan curves for supported PCs and laptops.",
            ("rem0o.fancontrol", AppLanguage.ZhCn) => "基于 CPU/GPU 温度传感器自定义风扇曲线（适用于支持的台式机与笔记本）。",
            ("emoacht.monitorian", AppLanguage.En) => "Quickly adjust external monitor brightness (DDC/CI) from the system tray.",
            ("emoacht.monitorian", AppLanguage.ZhCn) => "在系统托盘快速调节多台外接显示器亮度 (DDC/CI)。",
            ("xanderfrangos.twinkletray", AppLanguage.En) => "Windows 11 brightness slider for external monitors with hotkey support.",
            ("xanderfrangos.twinkletray", AppLanguage.ZhCn) => "Windows 11 风格外接显示器亮度滑块，支持快捷键。",
            _ => viFallback
        };
    }

    public static string TranslateHardwareMessage(string? msg)
    {
        if (string.IsNullOrWhiteSpace(msg) || _current == AppLanguage.Vi)
        {
            return msg ?? string.Empty;
        }
        if (msg == "Thiết bị không phải Lenovo Legion/LOQ.")
        {
            return _current == AppLanguage.En
                ? "This device is not a Lenovo Legion/LOQ laptop."
                : "当前设备不是联想 Legion/LOQ 笔记本。";
        }
        if (msg.Contains("EnergyDrv", StringComparison.OrdinalIgnoreCase))
        {
            return _current == AppLanguage.En
                ? "EnergyDrv or LENOVO_GAMEZONE_DATA not found (requires Administrator privileges & Lenovo driver)."
                : "未检测到 EnergyDrv 或 LENOVO_GAMEZONE_DATA（需要管理员权限及联想官方驱动）。";
        }
        if (msg == "Thiết bị không phải ASUS ROG/TUF.")
        {
            return _current == AppLanguage.En
                ? "This device is not an ASUS ROG/TUF laptop."
                : "当前设备不是华硕 ROG/TUF 笔记本。";
        }
        if (msg.Contains("ATKACPI", StringComparison.OrdinalIgnoreCase))
        {
            return _current == AppLanguage.En
                ? "Cannot open \\\\.\\ATKACPI (requires ASUS System Control Interface v3 & Administrator privileges)."
                : "无法打开 \\\\.\\ATKACPI（需要安装 ASUS System Control Interface v3 并以管理员身份运行）。";
        }
        return msg;
    }
}
