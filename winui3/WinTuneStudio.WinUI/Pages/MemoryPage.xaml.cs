using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Navigation;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Pages;

public sealed class ProcessRowVm
{
    public ProcessMemInfo Info { get; }
    public string MemoryLabel { get; }
    public string ProtectedLabel { get; }

    public ProcessRowVm(ProcessMemInfo info)
    {
        Info = info;
        MemoryLabel = UiHelpers.FormatMb(info.MemoryMb);
        ProtectedLabel = Loc.T("protected");
    }
}

public sealed partial class MemoryPage : Page
{
    private readonly DispatcherTimer _timer = new();
    private bool _polling;
    private List<ProcessMemInfo> _lastProcs = new();

    public MemoryPage()
    {
        InitializeComponent();
        _timer.Interval = TimeSpan.FromSeconds(2);
        _timer.Tick += async (_, _) => await LoadSnapshotAsync();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        Loc.LanguageChanged += OnLanguageChanged;
        ApplyLocalization();
        _ = LoadSnapshotAsync();
        _ = LoadAutoCleanConfigAsync();
        _ = LoadProcessesAsync();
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
        TitleText.Text = Loc.T("mem_title");
        SubtitleText.Text = Loc.T("mem_subtitle");
        PurgeStandbyToggle.OffContent = Loc.T("mem_ws_only");
        PurgeStandbyToggle.OnContent = Loc.T("mem_ws_standby");
        OptimizeBtnText.Text = Loc.T("mem_optimize_btn");

        BreakdownTitleText.Text = Loc.T("mem_breakdown");
        InUseLabel.Text = Loc.T("mem_in_use");
        StandbyLabel.Text = Loc.T("mem_standby");
        ModifiedLabel.Text = Loc.T("mem_modified");
        AvailableLabel.Text = Loc.T("mem_available");
        LastCleanInfo.Title = Loc.T("mem_clean_result");

        AutoCleanTitleText.Text = Loc.T("mem_autoclean");
        AutoCleanSwitch.OffContent = Loc.T("off");
        AutoCleanSwitch.OnContent = Loc.T("on");
        ThresholdPctBox.Header = Loc.T("mem_thr_pct");
        ThresholdMbBox.Header = Loc.T("mem_thr_mb");
        CooldownBox.Header = Loc.T("mem_cooldown");
        SaveAutoCleanButton.Content = Loc.T("mem_save_cfg");

        TopTitleText.Text = Loc.T("mem_top_title");
        TopSubText.Text = Loc.T("mem_top_sub");
        IncludeProtectedCheck.Content = Loc.T("mem_show_prot");
        RefreshProcsButton.Content = Loc.T("btn_refresh");
        ColPidText.Text = Loc.T("mem_col_pid");
        ColNameText.Text = Loc.T("mem_col_name");
        ColStateText.Text = Loc.T("mem_col_state");
        ColRamText.Text = Loc.T("mem_col_ram");

        if (_lastProcs.Count > 0)
        {
            ProcessListView.ItemsSource = _lastProcs.Select(p => new ProcessRowVm(p)).ToList();
        }
    }

    private async Task LoadSnapshotAsync()
    {
        if (_polling) return;
        _polling = true;
        try
        {
            TelemetrySnapshot snap = await WinTuneCoreBridge.Instance.GetTelemetrySnapshotAsync();
            InUseText.Text = UiHelpers.FormatMb(snap.RamInUseMb);
            StandbyText.Text = UiHelpers.FormatMb(snap.RamStandbyMb);
            ModifiedText.Text = UiHelpers.FormatMb(snap.RamModifiedMb);
            AvailableText.Text = UiHelpers.FormatMb(snap.RamAvailableMb);
            MemUsageBar.Value = snap.RamTotalMb > 0 ? Math.Clamp((double)snap.RamInUseMb / snap.RamTotalMb * 100.0, 0, 100) : 0;
        }
        catch
        {
            // Ignore transient timer polling errors; manual actions surface full errors.
        }
        finally
        {
            _polling = false;
        }
    }

    private async Task LoadAutoCleanConfigAsync()
    {
        try
        {
            AutoCleanConfig cfg = await WinTuneCoreBridge.Instance.GetAutoCleanConfigAsync();
            AutoCleanSwitch.IsOn = cfg.Enabled;
            ThresholdPctBox.Value = cfg.ThresholdFreePct;
            ThresholdMbBox.Value = cfg.ThresholdFreeMb;
            CooldownBox.Value = cfg.CooldownSecs;
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("mem_fail_title"), ex.Message);
        }
    }

    private async Task LoadProcessesAsync()
    {
        RefreshProcsButton.IsEnabled = false;
        try
        {
            bool includeProtected = IncludeProtectedCheck.IsChecked == true;
            _lastProcs = await WinTuneCoreBridge.Instance.GetTopProcessesAsync(25, includeProtected);
            ProcessListView.ItemsSource = _lastProcs.Select(p => new ProcessRowVm(p)).ToList();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("mem_fail_title"), ex.Message);
        }
        finally
        {
            RefreshProcsButton.IsEnabled = true;
        }
    }

    private async void OptimizeNowButton_Click(object sender, RoutedEventArgs e)
    {
        OptimizeNowButton.IsEnabled = false;
        try
        {
            bool purgeStandby = PurgeStandbyToggle.IsOn;
            MemoryCleanResult res = await WinTuneCoreBridge.Instance.OptimizeMemoryNowAsync(purgeStandby);

            string summary = $"{UiHelpers.FormatSignedMb(res.FreedMb)} ({UiHelpers.FormatMb(res.BeforeAvailableMb)} → {UiHelpers.FormatMb(res.AfterAvailableMb)}, {res.TrimmedProcesses} {Loc.T("dash_procs")})";
            LastCleanInfo.Message = summary;
            LastCleanInfo.Severity = res.Warnings.Count > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success;
            LastCleanInfo.IsOpen = true;

            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("mem_done_title"), summary);
            if (res.Warnings.Count > 0)
            {
                UiHelpers.Notify(InfoBarSeverity.Warning, Loc.T("mem_warn_title"), string.Join(" • ", res.Warnings));
            }

            await LoadSnapshotAsync();
            await LoadProcessesAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("mem_fail_title"), ex.Message);
        }
        finally
        {
            OptimizeNowButton.IsEnabled = true;
        }
    }

    private async void SaveAutoCleanButton_Click(object sender, RoutedEventArgs e)
    {
        SaveAutoCleanButton.IsEnabled = false;
        try
        {
            var cfg = new AutoCleanConfig
            {
                Enabled = AutoCleanSwitch.IsOn,
                ThresholdFreePct = (float)Math.Clamp(ThresholdPctBox.Value, 1, 90),
                ThresholdFreeMb = (ulong)Math.Max(0, ThresholdMbBox.Value),
                CooldownSecs = (ulong)Math.Max(30, CooldownBox.Value),
            };
            await WinTuneCoreBridge.Instance.UpdateAutoCleanConfigAsync(cfg);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("mem_save_cfg"), $"{(cfg.Enabled ? Loc.T("on") : Loc.T("off"))} (< {cfg.ThresholdFreePct:N0}%)");
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("mem_fail_title"), ex.Message);
        }
        finally
        {
            SaveAutoCleanButton.IsEnabled = true;
        }
    }

    private void IncludeProtectedCheck_Changed(object sender, RoutedEventArgs e) => _ = LoadProcessesAsync();

    private void RefreshProcsButton_Click(object sender, RoutedEventArgs e) => _ = LoadProcessesAsync();
}
