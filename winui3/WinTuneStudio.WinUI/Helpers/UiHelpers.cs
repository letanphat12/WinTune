using System;
using Microsoft.UI;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.UI;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Helpers;

public static class UiHelpers
{
    public static event Action<InfoBarSeverity, string, string>? ToastRequested;

    public static void Notify(InfoBarSeverity severity, string title, string message)
    {
        ToastRequested?.Invoke(severity, title, message);
    }

    public static string FormatNumber(double value, int decimals = 0)
    {
        return value.ToString($"N{decimals}", Loc.Culture);
    }

    public static string FormatBytes(ulong bytes)
    {
        const double kb = 1024.0;
        const double mb = kb * 1024.0;
        const double gb = mb * 1024.0;

        if (bytes >= gb) return $"{(bytes / gb).ToString("N2", Loc.Culture)} GB";
        if (bytes >= mb) return $"{(bytes / mb).ToString("N1", Loc.Culture)} MB";
        if (bytes >= kb) return $"{(bytes / kb).ToString("N0", Loc.Culture)} KB";
        return $"{bytes} B";
    }

    public static string FormatMb(ulong mb)
    {
        if (mb >= 1024) return $"{(mb / 1024.0).ToString("N1", Loc.Culture)} GB";
        return $"{mb.ToString("N0", Loc.Culture)} MB";
    }

    public static string FormatSignedMb(long mb)
    {
        string prefix = mb > 0 ? "+" : string.Empty;
        return $"{prefix}{mb.ToString("N0", Loc.Culture)} MB";
    }

    public static (string Label, SolidColorBrush Background, SolidColorBrush Foreground) GetRiskStyle(string riskLevel)
    {
        return riskLevel switch
        {
            "Safe" => (
                Loc.T("risk_safe"),
                new SolidColorBrush(Color.FromArgb(36, 16, 185, 129)),
                new SolidColorBrush(Color.FromArgb(255, 16, 185, 129))
            ),
            "Moderate" => (
                Loc.T("risk_moderate"),
                new SolidColorBrush(Color.FromArgb(36, 245, 158, 11)),
                new SolidColorBrush(Color.FromArgb(255, 217, 119, 6))
            ),
            "Advanced" => (
                Loc.T("risk_advanced"),
                new SolidColorBrush(Color.FromArgb(36, 239, 68, 68)),
                new SolidColorBrush(Color.FromArgb(255, 220, 38, 38))
            ),
            _ => (
                riskLevel,
                new SolidColorBrush(Color.FromArgb(32, 100, 116, 139)),
                new SolidColorBrush(Color.FromArgb(255, 148, 163, 184))
            ),
        };
    }

    public static string TranslateGrade(string grade) => grade switch
    {
        "Excellent" => Loc.T("grade_excellent"),
        "Good" => Loc.T("grade_good"),
        "Fair" => Loc.T("grade_fair"),
        "NeedsAttention" => Loc.T("grade_attention"),
        _ => grade,
    };

    public static SolidColorBrush GetGradeBrush(int score)
    {
        if (score >= 90) return new SolidColorBrush(Color.FromArgb(255, 16, 185, 129));
        if (score >= 75) return new SolidColorBrush(Color.FromArgb(255, 14, 165, 233));
        if (score >= 50) return new SolidColorBrush(Color.FromArgb(255, 245, 158, 11));
        return new SolidColorBrush(Color.FromArgb(255, 239, 68, 68));
    }

    public static string TranslateStartupSource(string source) => source switch
    {
        "RegistryHkcu" => Loc.T("src_hkcu"),
        "RegistryHklm" => Loc.T("src_hklm"),
        "StartupFolder" => Loc.T("src_folder"),
        "ScheduledTask" => Loc.T("src_task"),
        _ => source,
    };

    public static string TranslateServiceStatus(string status) => status switch
    {
        "Running" => Loc.T("svc_running"),
        "Stopped" => Loc.T("svc_stopped"),
        "Paused" => Loc.T("svc_paused"),
        "Pending" => Loc.T("svc_pending"),
        _ => status,
    };

    public static string TranslateServiceStartMode(string mode) => mode switch
    {
        "Automatic" => Loc.T("mode_auto"),
        "Manual" => Loc.T("mode_manual"),
        "Disabled" => Loc.T("mode_disabled"),
        _ => mode,
    };

    public static string TranslateModule(string module) => module switch
    {
        "Dashboard" => Loc.T("nav_dashboard"),
        "Memory" => Loc.T("nav_memory"),
        "StartupServices" => Loc.T("nav_startup"),
        "Cleaner" => Loc.T("nav_cleaner"),
        "Tweaks" => Loc.T("nav_tweaks"),
        "Bloatware" => Loc.T("nav_bloatware"),
        "Hardware" => Loc.T("nav_hardware"),
        "Safety" => Loc.T("nav_safety"),
        _ => module,
    };

    public static string TranslateGpuPreference(string pref) => pref switch
    {
        "HighPerformance" => Loc.T("gpu_high"),
        "PowerSaving" => Loc.T("gpu_save"),
        "SystemDefault" => Loc.T("gpu_default"),
        _ => pref,
    };

    public static string FormatTimestamp(string iso)
    {
        if (DateTimeOffset.TryParse(iso, out var dto))
        {
            return dto.ToLocalTime().ToString("dd/MM/yyyy HH:mm:ss", Loc.Culture);
        }
        return iso;
    }

    public static SolidColorBrush WhiteBrush { get; } = new(Colors.White);
}
