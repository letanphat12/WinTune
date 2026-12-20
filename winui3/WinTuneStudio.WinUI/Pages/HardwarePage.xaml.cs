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

public sealed class OemToolRowVm
{
    public OemToolEntry Entry { get; }
    public string DescriptionDisplay { get; }
    public string InstallLabel { get; }

    public OemToolRowVm(OemToolEntry entry)
    {
        Entry = entry;
        DescriptionDisplay = Loc.TranslateOemToolDesc(entry.WingetId, entry.Description);
        InstallLabel = Loc.T("hw_install_btn");
    }
}

public sealed partial class HardwarePage : Page
{
    private OemHardwareStatus? _status;
    private bool _suppressEvents;

    public HardwarePage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        Loc.LanguageChanged += OnLanguageChanged;
        ApplyLocalization();
        _ = LoadStatusAsync();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        Loc.LanguageChanged -= OnLanguageChanged;
        base.OnNavigatedFrom(e);
    }

    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(ApplyLocalization);

    private void ApplyLocalization()
    {
        TitleText.Text = Loc.T("hw_title");
        SubtitleText.Text = Loc.T("hw_subtitle");
        RefreshButton.Content = Loc.T("btn_refresh");

        DisplayTitleText.Text = Loc.T("hw_display_title");

        LenovoTitleText.Text = Loc.T("hw_lenovo_title");
        LenovoBatLabel.Text = Loc.T("hw_lenovo_bat");
        LenovoBatNormalBtn.Content = Loc.T("hw_lenovo_normal");
        LenovoBatConsBtn.Content = Loc.T("hw_lenovo_cons");
        LenovoBatRapidBtn.Content = Loc.T("hw_lenovo_rapid");
        LenovoThermalLabel.Text = Loc.T("hw_lenovo_thermal");
        LenovoQuietBtn.Content = Loc.T("hw_quiet");
        LenovoBalancedBtn.Content = Loc.T("hw_balanced");
        LenovoPerfBtn.Content = Loc.T("hw_performance");
        LenovoOverdriveToggle.Header = Loc.T("hw_overdrive");
        LenovoOverdriveToggle.OnContent = Loc.T("on");
        LenovoOverdriveToggle.OffContent = Loc.T("off");

        AsusTitleText.Text = Loc.T("hw_asus_title");
        AsusBatLimitLabel.Text = Loc.T("hw_asus_bat_limit");
        AsusApplyLimitBtn.Content = Loc.T("hw_asus_apply_limit");
        AsusPerfLabel.Text = Loc.T("hw_asus_perf");
        AsusSilentBtn.Content = Loc.T("hw_asus_silent");
        AsusBalancedBtn.Content = Loc.T("hw_balanced");
        AsusTurboBtn.Content = Loc.T("hw_asus_turbo");
        AsusEcoToggle.Header = Loc.T("hw_asus_eco");
        AsusEcoToggle.OnContent = Loc.T("on");
        AsusEcoToggle.OffContent = Loc.T("off");
        AsusOverdriveToggle.Header = Loc.T("hw_overdrive");
        AsusOverdriveToggle.OnContent = Loc.T("on");
        AsusOverdriveToggle.OffContent = Loc.T("off");

        HubTitleText.Text = Loc.T("hw_hub_title");
        HubSubtitleText.Text = Loc.T("hw_hub_sub");

        RenderStatus();
    }

    private async Task LoadStatusAsync()
    {
        RefreshButton.IsEnabled = false;
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;

        try
        {
            _status = await WinTuneCoreBridge.Instance.GetOemHardwareStatusAsync();
            RenderStatus();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("hw_title"), ex.Message);
        }
        finally
        {
            RefreshButton.IsEnabled = true;
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
        }
    }

    private static void SetButtonActive(Button btn, bool active)
    {
        if (active && Application.Current.Resources.TryGetValue("AccentButtonStyle", out var accent) && accent is Style style)
        {
            btn.Style = style;
        }
        else
        {
            btn.ClearValue(FrameworkElement.StyleProperty);
        }
    }

    private void RenderStatus()
    {
        if (_status is null) return;

        _suppressEvents = true;
        try
        {
            var specs = _status.Specs;
            string model = string.Join(" ", new[] { specs.Manufacturer, specs.Model }.Where(s => !string.IsNullOrWhiteSpace(s)));
            DeviceModelText.Text = string.IsNullOrWhiteSpace(model) ? "--" : model;
            OemBadgeText.Text = string.IsNullOrWhiteSpace(specs.DetectedOem) ? "Other" : specs.DetectedOem;
            string gpus = specs.GpuNames.Count > 0 ? string.Join(" / ", specs.GpuNames) : "--";
            DeviceSpecsLineText.Text = $"{specs.CpuName}  •  {gpus}";
            DeviceRamText.Text = specs.TotalRamGb > 0 ? $"{UiHelpers.FormatNumber(specs.TotalRamGb, 1)} GB RAM" : "--";

            // Display refresh rate
            RefreshRatePanel.Children.Clear();
            if (_status.Display is not null)
            {
                var d = _status.Display;
                DisplayInfoText.Text = $"{d.Width}×{d.Height} @ {d.CurrentHz} Hz";
                foreach (uint hz in d.SupportedHz.OrderBy(h => h))
                {
                    var btn = new Button
                    {
                        Content = $"{hz} Hz",
                        Tag = hz,
                        MinWidth = 76
                    };
                    SetButtonActive(btn, hz == d.CurrentHz);
                    btn.Click += RefreshRateBtn_Click;
                    RefreshRatePanel.Children.Add(btn);
                }
            }
            else
            {
                DisplayInfoText.Text = Loc.T("hw_not_supported");
            }

            // Lenovo
            var lenovo = _status.Lenovo;
            LenovoBatNormalBtn.IsEnabled = lenovo.BatterySupported;
            LenovoBatConsBtn.IsEnabled = lenovo.BatterySupported;
            LenovoBatRapidBtn.IsEnabled = lenovo.BatterySupported;
            SetButtonActive(LenovoBatNormalBtn, lenovo.BatteryMode == "Normal");
            SetButtonActive(LenovoBatConsBtn, lenovo.BatteryMode == "Conservation");
            SetButtonActive(LenovoBatRapidBtn, lenovo.BatteryMode == "RapidCharge");

            LenovoQuietBtn.IsEnabled = lenovo.GamezoneSupported;
            LenovoBalancedBtn.IsEnabled = lenovo.GamezoneSupported;
            LenovoPerfBtn.IsEnabled = lenovo.GamezoneSupported;
            SetButtonActive(LenovoQuietBtn, lenovo.ThermalMode == "Quiet");
            SetButtonActive(LenovoBalancedBtn, lenovo.ThermalMode == "Balanced");
            SetButtonActive(LenovoPerfBtn, lenovo.ThermalMode == "Performance");

            LenovoOverdriveToggle.IsEnabled = lenovo.OverdriveSupported;
            LenovoOverdriveToggle.IsOn = lenovo.OverdriveEnabled == true;
            LenovoStatusText.Text = (!lenovo.BatterySupported && !lenovo.GamezoneSupported)
                ? (string.IsNullOrWhiteSpace(lenovo.Message) ? Loc.T("hw_not_supported") : Loc.TranslateHardwareMessage(lenovo.Message))
                : Loc.TranslateHardwareMessage(lenovo.Message);

            // ASUS
            var asus = _status.Asus;
            AsusBatLimitSlider.IsEnabled = asus.BatteryLimitSupported;
            AsusApplyLimitBtn.IsEnabled = asus.BatteryLimitSupported;
            if (asus.BatteryLimitPct is uint pct && pct >= 40 && pct <= 100)
            {
                AsusBatLimitSlider.Value = pct;
                AsusBatLimitValueText.Text = $"{pct}%";
            }

            AsusSilentBtn.IsEnabled = asus.PerformanceSupported;
            AsusBalancedBtn.IsEnabled = asus.PerformanceSupported;
            AsusTurboBtn.IsEnabled = asus.PerformanceSupported;
            SetButtonActive(AsusSilentBtn, asus.PerformanceMode == "Silent");
            SetButtonActive(AsusBalancedBtn, asus.PerformanceMode == "Balanced");
            SetButtonActive(AsusTurboBtn, asus.PerformanceMode == "Turbo");

            AsusEcoToggle.IsEnabled = asus.GpuEcoSupported;
            AsusEcoToggle.IsOn = asus.GpuEcoEnabled == true;

            AsusOverdriveToggle.IsEnabled = asus.OverdriveSupported;
            AsusOverdriveToggle.IsOn = asus.OverdriveEnabled == true;

            AsusStatusText.Text = !asus.AcpiSupported
                ? (string.IsNullOrWhiteSpace(asus.Message) ? Loc.T("hw_not_supported") : Loc.TranslateHardwareMessage(asus.Message))
                : Loc.TranslateHardwareMessage(asus.Message);

            // Recommended OEM tools
            ToolsItemsControl.ItemsSource = _status.RecommendedTools
                .Select(t => new OemToolRowVm(t))
                .ToList();
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadStatusAsync();

    private async void RefreshRateBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not uint hz) return;
        await RunHardwareActionAsync(Loc.T("hw_display_title"), async () =>
        {
            var updated = await WinTuneCoreBridge.Instance.SetDisplayRefreshRateAsync(hz);
            if (_status is not null) _status.Display = updated;
            RenderStatus();
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_display_title"), $"{updated.Width}×{updated.Height} @ {updated.CurrentHz} Hz");
        });
    }

    private async void LenovoBatBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string mode) return;
        await RunHardwareActionAsync(Loc.T("hw_lenovo_title"), async () =>
        {
            string applied = await WinTuneCoreBridge.Instance.LenovoSetBatteryModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_lenovo_bat"), applied);
            await LoadStatusAsync();
        });
    }

    private async void LenovoThermalBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string mode) return;
        await RunHardwareActionAsync(Loc.T("hw_lenovo_title"), async () =>
        {
            string applied = await WinTuneCoreBridge.Instance.LenovoSetThermalModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_lenovo_thermal"), applied);
            await LoadStatusAsync();
        });
    }

    private async void LenovoOverdriveToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LenovoOverdriveToggle.IsOn;
        await RunHardwareActionAsync(Loc.T("hw_overdrive"), async () =>
        {
            bool applied = await WinTuneCoreBridge.Instance.LenovoSetOverdriveAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_overdrive"), applied ? Loc.T("on") : Loc.T("off"));
            await LoadStatusAsync();
        });
    }

    private void AsusBatLimitSlider_ValueChanged(object sender, Microsoft.UI.Xaml.Controls.Primitives.RangeBaseValueChangedEventArgs e)
    {
        if (AsusBatLimitValueText is not null)
        {
            AsusBatLimitValueText.Text = $"{(uint)Math.Round(e.NewValue)}%";
        }
    }

    private async void AsusApplyLimitBtn_Click(object sender, RoutedEventArgs e)
    {
        uint limit = (uint)Math.Round(AsusBatLimitSlider.Value);
        await RunHardwareActionAsync(Loc.T("hw_asus_title"), async () =>
        {
            uint applied = await WinTuneCoreBridge.Instance.AsusSetBatteryLimitAsync(limit);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_bat_limit"), $"{applied}%");
            await LoadStatusAsync();
        });
    }

    private async void AsusPerfBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string mode) return;
        await RunHardwareActionAsync(Loc.T("hw_asus_title"), async () =>
        {
            string applied = await WinTuneCoreBridge.Instance.AsusSetPerformanceModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_perf"), applied);
            await LoadStatusAsync();
        });
    }

    private async void AsusEcoToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = AsusEcoToggle.IsOn;
        await RunHardwareActionAsync(Loc.T("hw_asus_eco"), async () =>
        {
            bool applied = await WinTuneCoreBridge.Instance.AsusSetGpuEcoAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_eco"), applied ? Loc.T("on") : Loc.T("off"));
            await LoadStatusAsync();
        });
    }

    private async void AsusOverdriveToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = AsusOverdriveToggle.IsOn;
        await RunHardwareActionAsync(Loc.T("hw_overdrive"), async () =>
        {
            bool applied = await WinTuneCoreBridge.Instance.AsusSetOverdriveAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_overdrive"), applied ? Loc.T("on") : Loc.T("off"));
            await LoadStatusAsync();
        });
    }

    private async void InstallToolBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string wingetId) return;
        btn.IsEnabled = false;
        await RunHardwareActionAsync(wingetId, async () =>
        {
            string msg = await WinTuneCoreBridge.Instance.InstallOemToolWingetAsync(wingetId);
            UiHelpers.Notify(InfoBarSeverity.Success, wingetId, msg);
        });
        btn.IsEnabled = true;
    }

    private async Task RunHardwareActionAsync(string title, Func<Task> action)
    {
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;
        try
        {
            await action();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, title, ex.Message);
            await LoadStatusAsync();
        }
        finally
        {
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
        }
    }
}
