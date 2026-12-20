using System;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Pages;

public sealed partial class DashboardPage : Page
{
    private readonly DispatcherTimer _timer = new();
    private bool _polling;
    private TelemetrySnapshot? _lastSnap;
    private QuickHealthResponse? _lastScan;
    private SystemSpecs? _lastSpecs;

    public DashboardPage()
    {
        InitializeComponent();
        _timer.Interval = TimeSpan.FromSeconds(1);
        _timer.Tick += async (_, _) => await RefreshTelemetryAsync();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        Loc.LanguageChanged += OnLanguageChanged;
        ApplyLocalization();
        _ = LoadSpecsAndPromptAsync();
        _ = RefreshTelemetryAsync();
        _timer.Start();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        _timer.Stop();
        Loc.LanguageChanged -= OnLanguageChanged;
        base.OnNavigatedFrom(e);
    }

    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(ApplyLocalization);

    private void ApplyLocalization()
    {
        TitleText.Text = Loc.T("dash_title");
        SubtitleText.Text = Loc.T("dash_subtitle");
        QuickScanBtnText.Text = Loc.T("dash_quick_scan");
        ErrorBanner.Title = Loc.T("dash_telemetry_err");

        RamCardLabel.Text = Loc.T("dash_ram_title");
        CpuCardLabel.Text = Loc.T("dash_cpu_title");
        DiskCardLabel.Text = Loc.T("dash_disk_title");
        DiskSubLabel.Text = Loc.T("dash_disk_sub");
        PowerCardLabel.Text = Loc.T("dash_power_title");

        DiagTitleText.Text = Loc.T("dash_diag_title");
        ScanEmptyText.Text = Loc.T("dash_diag_empty");
        IssuesHeaderText.Text = Loc.T("dash_issues");
        RecsHeaderText.Text = Loc.T("dash_recs");
        SpecsTitleText.Text = Loc.T("dash_specs_title");
        RestorePromptBanner.Title = Loc.T("dash_rp_banner_title");
        RestorePromptBanner.Message = Loc.T("dash_rp_banner_msg");
        CreatePromptRpButton.Content = Loc.T("dash_rp_create_now");

        if (_lastSpecs is not null) RenderSpecs(_lastSpecs);
        if (_lastSnap is not null) RenderTelemetry(_lastSnap);
        if (_lastScan is not null) RenderHealthScan(_lastScan);
        else ScanSubtitleText.Text = Loc.T("dash_diag_sub");
    }

    private void RenderSpecs(SystemSpecs s)
    {
        string gpu = s.GpuNames.Count > 0 ? string.Join(" / ", s.GpuNames) : "—";
        SpecsHeadlineText.Text = $"{s.Manufacturer} {s.Model}  •  {s.CpuName}";
        SpecsDetailText.Text = $"GPU: {gpu}  •  RAM: {UiHelpers.FormatNumber(s.TotalRamGb, 1)} GB";
        SpecsOsText.Text = $"{s.OsName} (Build {s.OsBuild})";
    }

    private async Task LoadSpecsAndPromptAsync()
    {
        try
        {
            var specsTask = WinTuneCoreBridge.Instance.GetSystemSpecsAsync();
            var sessionsTask = WinTuneCoreBridge.Instance.ListAuditSessionsAsync();
            await Task.WhenAll(specsTask, sessionsTask);

            _lastSpecs = specsTask.Result;
            RenderSpecs(_lastSpecs);

            bool hasRp = false;
            foreach (var sess in sessionsTask.Result)
            {
                if (sess.RestorePointCreated) { hasRp = true; break; }
            }
            RestorePromptBanner.IsOpen = !hasRp;
        }
        catch
        {
            // Non-blocking optional banner/specs.
        }
    }

    private async void CreatePromptRpButton_Click(object sender, RoutedEventArgs e)
    {
        CreatePromptRpButton.IsEnabled = false;
        try
        {
            var res = await WinTuneCoreBridge.Instance.CreateManualRestorePointAsync(Loc.T("sf_rp_default"));
            if (res.Created)
            {
                RestorePromptBanner.IsOpen = false;
                UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("sf_rp_title"), res.Description);
            }
            else
            {
                UiHelpers.Notify(InfoBarSeverity.Warning, Loc.T("sf_rp_title"), $"{res.Warning} {res.Remediation}".Trim());
            }
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("sf_rp_title"), ex.Message);
        }
        finally
        {
            CreatePromptRpButton.IsEnabled = true;
        }
    }

    private void RenderTelemetry(TelemetrySnapshot snap)
    {
        double ramPct = snap.RamTotalMb > 0 ? (double)snap.RamInUseMb / snap.RamTotalMb * 100.0 : 0.0;
        RamHeadlineText.Text = $"{UiHelpers.FormatMb(snap.RamInUseMb)} / {UiHelpers.FormatMb(snap.RamTotalMb)}";
        RamUsageBar.Value = Math.Clamp(ramPct, 0, 100);
        RamDetailText.Text = $"{Loc.T("dash_standby")}: {UiHelpers.FormatMb(snap.RamStandbyMb)} • {Loc.T("dash_free")}: {UiHelpers.FormatMb(snap.RamAvailableMb)}";

        CpuHeadlineText.Text = $"{UiHelpers.FormatNumber(snap.CpuUsagePct, 1)} %";
        CpuUsageBar.Value = Math.Clamp(snap.CpuUsagePct, 0, 100);
        CpuDetailText.Text = $"{Loc.T("dash_clock")}: {UiHelpers.FormatNumber(snap.CpuFreqMhz)} MHz • {snap.ProcessCount} {Loc.T("dash_procs")}";

        DiskHeadlineText.Text = $"{UiHelpers.FormatNumber(snap.SystemDriveFreeGb, 1)} GB {Loc.T("dash_free_suffix")}";
        DiskIoText.Text = $"{Loc.T("dash_read")}: {UiHelpers.FormatNumber(snap.DiskReadKbps)} KB/s • {Loc.T("dash_write")}: {UiHelpers.FormatNumber(snap.DiskWriteKbps)} KB/s";

        if (snap.BatteryPercent.HasValue)
        {
            string state = snap.IsCharging == true ? Loc.T("dash_charging") : Loc.T("dash_on_battery");
            BatteryHeadlineText.Text = $"{UiHelpers.FormatNumber(snap.BatteryPercent.Value, 0)}% ({state})";
        }
        else
        {
            BatteryHeadlineText.Text = Loc.T("dash_ac_direct");
        }
        PowerPlanText.Text = $"Power Plan: {snap.PowerPlanName}";
    }

    private void RenderHealthScan(QuickHealthResponse res)
    {
        ScanEmptyPanel.Visibility = Visibility.Collapsed;
        ScanResultPanel.Visibility = Visibility.Visible;

        HealthScoreText.Text = res.Report.Score.ToString();
        HealthScoreText.Foreground = UiHelpers.GetGradeBrush(res.Report.Score);
        HealthGradeText.Text = UiHelpers.TranslateGrade(res.Report.Grade);
        HealthGradeText.Foreground = UiHelpers.GetGradeBrush(res.Report.Score);
        HealthMetricsText.Text = $"{Loc.T("dash_junk_found")}: {UiHelpers.FormatBytes(res.JunkBytes)}\n{Loc.T("dash_startup_on")}: {res.EnabledStartupCount} {Loc.T("dash_m_unit")}";
        ScanSubtitleText.Text = $"{res.Report.Score}/100 ({UiHelpers.TranslateGrade(res.Report.Grade)})";

        IssuesListPanel.Children.Clear();
        if (res.Report.Issues.Count == 0)
        {
            IssuesListPanel.Children.Add(new TextBlock { Text = Loc.T("dash_no_issues"), FontSize = 13 });
        }
        else
        {
            foreach (string issue in res.Report.Issues)
            {
                IssuesListPanel.Children.Add(new TextBlock { Text = $"• {Loc.TranslateHealthText(issue)}", FontSize = 13, TextWrapping = TextWrapping.Wrap });
            }
        }

        RecommendationsListPanel.Children.Clear();
        if (res.Report.Recommendations.Count == 0)
        {
            RecommendationsListPanel.Children.Add(new TextBlock { Text = Loc.T("dash_healthy"), FontSize = 13 });
        }
        else
        {
            foreach (string rec in res.Report.Recommendations)
            {
                RecommendationsListPanel.Children.Add(new TextBlock { Text = $"→ {Loc.TranslateHealthText(rec)}", FontSize = 13, TextWrapping = TextWrapping.Wrap });
            }
        }
    }

    private async Task RefreshTelemetryAsync()
    {
        if (_polling) return;
        _polling = true;
        try
        {
            _lastSnap = await WinTuneCoreBridge.Instance.GetTelemetrySnapshotAsync();
            ErrorBanner.IsOpen = false;
            RenderTelemetry(_lastSnap);
        }
        catch (Exception ex)
        {
            ErrorBanner.Message = ex.Message;
            ErrorBanner.IsOpen = true;
        }
        finally
        {
            _polling = false;
        }
    }

    private async void QuickScanButton_Click(object sender, RoutedEventArgs e)
    {
        QuickScanButton.IsEnabled = false;
        ScanProgressRing.IsActive = true;
        ScanProgressRing.Visibility = Visibility.Visible;

        try
        {
            _lastScan = await WinTuneCoreBridge.Instance.RunQuickHealthScanAsync();
            RenderHealthScan(_lastScan);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("dash_scan_done_title"), $"{_lastScan.Report.Score}/100 ({UiHelpers.TranslateGrade(_lastScan.Report.Grade)})");
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("dash_scan_fail_title"), ex.Message);
        }
        finally
        {
            QuickScanButton.IsEnabled = true;
            ScanProgressRing.IsActive = false;
            ScanProgressRing.Visibility = Visibility.Collapsed;
        }
    }
}
