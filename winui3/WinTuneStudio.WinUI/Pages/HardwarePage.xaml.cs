using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using Windows.UI;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;
using WinTuneStudio.WinUI.Windows;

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
    private SystemSpecs? _specs;
    private LenovoFullStatus? _lenovo;
    private OemHardwareStatus? _asusHub;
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
        _ = LoadAllAsync();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        Loc.LanguageChanged -= OnLanguageChanged;
        base.OnNavigatedFrom(e);
    }

    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(ApplyLocalization);

    private void ApplyLocalization()
    {
        RefreshButton.Content = Loc.T("btn_refresh");

        // Lenovo labels
        LlSecPowerText.Text = Loc.T("ll_sec_power");
        LlSecDisplayText.Text = Loc.T("ll_sec_display");
        LlSecGraphicsText.Text = Loc.T("ll_sec_graphics");
        LlSecOtherText.Text = Loc.T("ll_sec_other");
        LlSecLocksText.Text = Loc.T("ll_sec_locks");

        LlPowerModeTitle.Text = Loc.T("ll_power_mode");
        LlPowerModeDesc.Text = Loc.T("ll_power_mode_desc");
        LlModeQuietItem.Content = Loc.T("hw_quiet");
        LlModeBalancedItem.Content = Loc.T("hw_balanced");
        LlModePerfItem.Content = Loc.T("hw_performance");
        LlModeCustomItem.Content = Loc.T("ll_mode_custom");

        LlBatModeTitle.Text = Loc.T("ll_bat_mode");
        LlBatModeDesc.Text = Loc.T("ll_bat_mode_desc");
        LlBatNormalItem.Content = Loc.T("hw_lenovo_normal");
        LlBatConsItem.Content = Loc.T("hw_lenovo_cons");
        LlBatRapidItem.Content = Loc.T("hw_lenovo_rapid");

        LlNightChargeTitle.Text = Loc.T("ll_night_charge");
        LlNightChargeDesc.Text = Loc.T("ll_night_charge_desc");
        LlAlwaysUsbTitle.Text = Loc.T("ll_always_usb");
        LlAlwaysUsbDesc.Text = Loc.T("ll_always_usb_desc");
        LlUsbOffItem.Content = Loc.T("off");
        LlUsbSleepItem.Content = Loc.T("ll_usb_sleep");
        LlUsbAlwaysItem.Content = Loc.T("ll_usb_always");

        LlInstantBootTitle.Text = Loc.T("ll_instant_boot");
        LlInstantBootDesc.Text = Loc.T("ll_instant_boot_desc");
        LlIbOffItem.Content = Loc.T("off");
        LlIbAcItem.Content = Loc.T("ll_ib_ac");
        LlIbPdItem.Content = Loc.T("ll_ib_pd");
        LlIbBothItem.Content = Loc.T("ll_ib_both");

        LlFlipBootTitle.Text = Loc.T("ll_flip_boot");
        LlFlipBootDesc.Text = Loc.T("ll_flip_boot_desc");

        DisplayTitleText.Text = Loc.T("hw_display_title");
        LlOverdriveTitle.Text = Loc.T("ll_overdrive");
        LlOverdriveDesc.Text = Loc.T("ll_overdrive_desc");
        LlTurnOffTitle.Text = Loc.T("ll_turn_off_mon");
        LlTurnOffDesc.Text = Loc.T("ll_turn_off_mon_desc");
        LlTurnOffBtn.Content = Loc.T("ll_turn_off_btn");

        LlGpuModeTitle.Text = Loc.T("ll_gpu_mode");
        LlGpuModeDesc.Text = Loc.T("ll_gpu_mode_desc");
        LlGpuHybridItem.Content = Loc.T("ll_gpu_hybrid");
        LlGpuIgpuItem.Content = Loc.T("ll_gpu_igpu");
        LlGpuAutoItem.Content = Loc.T("ll_gpu_auto");
        LlGpuDgpuItem.Content = Loc.T("ll_gpu_dgpu");

        LlDgpuTitle.Text = Loc.T("ll_dgpu_title");
        LlDgpuDesc.Text = Loc.T("ll_dgpu_desc");
        LlDgpuDropBtn.Content = Loc.T("ll_dgpu_deactivate");
        LlDgpuRestartItem.Text = Loc.T("ll_dgpu_restart");
        LlDgpuKillItem.Text = Loc.T("ll_dgpu_kill");

        LlGpuOcTitle.Text = Loc.T("ll_gpu_oc");
        LlGpuOcDesc.Text = Loc.T("ll_gpu_oc_desc");

        LlMicTitle.Text = Loc.T("ll_mic");
        LlMicDesc.Text = Loc.T("ll_mic_desc");
        LlKbdLightTitle.Text = Loc.T("ll_kbd_light");
        LlKbdLightDesc.Text = Loc.T("ll_kbd_light_desc");
        LlLightOffItem.Content = Loc.T("off");
        LlLightLowItem.Content = Loc.T("ll_light_low");
        LlLightHighItem.Content = Loc.T("ll_light_high");
        LlPanelLogoTitle.Text = Loc.T("ll_panel_logo");
        LlPanelLogoDesc.Text = Loc.T("ll_panel_logo_desc");

        LlTpLockTitle.Text = Loc.T("ll_tp_lock");
        LlTpLockDesc.Text = Loc.T("ll_tp_lock_desc");
        LlFnLockTitle.Text = Loc.T("ll_fn_lock");
        LlFnLockDesc.Text = Loc.T("ll_fn_lock_desc");
        LlWinLockTitle.Text = Loc.T("ll_win_lock");
        LlWinLockDesc.Text = Loc.T("ll_win_lock_desc");
        LenovoVantageWarning.Message = Loc.T("ll_vantage_warn");

        // ASUS labels
        AsusDisplayTitleText.Text = Loc.T("hw_display_title");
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

        RenderCurrentView();
    }

    private async Task LoadAllAsync()
    {
        RefreshButton.IsEnabled = false;
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;

        try
        {
            _specs = await WinTuneCoreBridge.Instance.GetSystemSpecsAsync();
            if (string.Equals(_specs.DetectedOem, "Lenovo", StringComparison.OrdinalIgnoreCase))
            {
                var lenovoTask = WinTuneCoreBridge.Instance.GetLenovoFullStatusAsync();
                var hubTask = WinTuneCoreBridge.Instance.GetOemHardwareStatusAsync();
                await Task.WhenAll(lenovoTask, hubTask);
                _lenovo = lenovoTask.Result;
                _asusHub = hubTask.Result;
            }
            else if (string.Equals(_specs.DetectedOem, "Asus", StringComparison.OrdinalIgnoreCase))
            {
                _asusHub = await WinTuneCoreBridge.Instance.GetOemHardwareStatusAsync();
            }
            RenderCurrentView();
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

    private void RenderCurrentView()
    {
        if (_specs is null) return;

        string oem = _specs.DetectedOem ?? "Other";
        bool isLenovo = string.Equals(oem, "Lenovo", StringComparison.OrdinalIgnoreCase);
        bool isAsus = string.Equals(oem, "Asus", StringComparison.OrdinalIgnoreCase);

        LenovoRootPanel.Visibility = isLenovo ? Visibility.Visible : Visibility.Collapsed;
        AsusRootPanel.Visibility = isAsus ? Visibility.Visible : Visibility.Collapsed;

        TitleText.Text = isLenovo ? Loc.T("nav_oem_lenovo") : (isAsus ? Loc.T("nav_oem_asus") : Loc.T("hw_title"));
        OemBadgeText.Text = oem;
        string gpus = _specs.GpuNames.Count > 0 ? string.Join(" / ", _specs.GpuNames) : "--";
        DeviceSpecsLineText.Text = $"{_specs.Manufacturer} {_specs.Model}  •  {_specs.CpuName}  •  {gpus}";

        if (isLenovo && _lenovo is not null)
        {
            RenderLenovo(_lenovo);
        }
        else if (isAsus && _asusHub is not null)
        {
            RenderAsus(_asusHub);
        }

        // Filter OEM Companion Hub to strictly matching OEM + Other (never show G-Helper on Lenovo!)
        if (_asusHub is not null && (isLenovo || isAsus))
        {
            var matched = _asusHub.RecommendedTools
                .Where(t => string.Equals(t.Oem, oem, StringComparison.OrdinalIgnoreCase)
                         || string.Equals(t.Oem, "Other", StringComparison.OrdinalIgnoreCase))
                .Select(t => new OemToolRowVm(t))
                .ToList();
            ToolsItemsControl.ItemsSource = matched;
            HubCard.Visibility = matched.Count > 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        else
        {
            HubCard.Visibility = Visibility.Collapsed;
        }
    }

    private void RenderRefreshRates(StackPanel panel, TextBlock infoText, DisplayRefreshInfo? display)
    {
        panel.Children.Clear();
        if (display is null)
        {
            infoText.Text = Loc.T("hw_not_supported");
            return;
        }
        infoText.Text = $"{display.Width}×{display.Height} @ {display.CurrentHz} Hz";
        foreach (uint hz in display.SupportedHz.OrderBy(h => h))
        {
            var btn = new Button { Content = $"{hz} Hz", Tag = hz, MinWidth = 74 };
            SetButtonActive(btn, hz == display.CurrentHz);
            btn.Click += RefreshRateBtn_Click;
            panel.Children.Add(btn);
        }
    }

    private void RenderLenovo(LenovoFullStatus st)
    {
        _suppressEvents = true;
        try
        {
            LenovoVantageWarning.IsOpen = st.VantageRunning || st.LegionZoneRunning;
            if (!string.IsNullOrWhiteSpace(st.Message))
            {
                LenovoDriverWarning.Message = Loc.TranslateHardwareMessage(st.Message);
                LenovoDriverWarning.IsOpen = true;
            }
            else
            {
                LenovoDriverWarning.IsOpen = false;
            }

            // Power
            LlPowerModeCombo.IsEnabled = st.PowerModeSupported;
            LlPowerModeCombo.SelectedValue = st.PowerMode;
            LlCustomGearBtn.IsEnabled = st.CustomModeSupported;

            LlBatModeCombo.IsEnabled = st.BatteryModeSupported;
            LlBatModeCombo.SelectedValue = st.BatteryMode;

            LlNightChargeToggle.IsEnabled = st.BatteryNightChargeSupported;
            LlNightChargeToggle.IsOn = st.BatteryNightCharge == true;

            LlAlwaysUsbCombo.IsEnabled = st.AlwaysOnUsbSupported;
            LlAlwaysUsbCombo.SelectedValue = st.AlwaysOnUsb;

            LlInstantBootCombo.IsEnabled = st.InstantBootSupported;
            LlInstantBootCombo.SelectedValue = st.InstantBoot;

            LlFlipBootToggle.IsEnabled = st.FlipToBootSupported;
            LlFlipBootToggle.IsOn = st.FlipToBoot == true;

            // Display
            RenderRefreshRates(RefreshRatePanel, DisplayInfoText, st.Display);
            LenovoOverdriveToggle.IsEnabled = st.OverdriveSupported;
            LenovoOverdriveToggle.IsOn = st.OverdriveEnabled == true;

            // Graphics
            LlHybridCombo.IsEnabled = st.HybridModeSupported;
            LlGpuHybridItem.IsEnabled = st.DgpuSupportedModes.Contains("Hybrid");
            LlGpuIgpuItem.IsEnabled = st.DgpuSupportedModes.Contains("HybridIgpuOnly");
            LlGpuAutoItem.IsEnabled = st.DgpuSupportedModes.Contains("HybridAuto");
            LlGpuDgpuItem.IsEnabled = st.DgpuSupportedModes.Contains("DgpuOnly");
            LlHybridCombo.SelectedValue = st.HybridMode;

            // dGPU status
            bool isActive = st.Dgpu.State == "Active";
            bool isPoweredOff = st.Dgpu.State == "PoweredOff" || st.Dgpu.State == "NotFound";
            LlDgpuDot.Fill = new SolidColorBrush(
                isActive ? Color.FromArgb(255, 16, 185, 129)
                : isPoweredOff ? Color.FromArgb(255, 100, 116, 139)
                : Color.FromArgb(255, 245, 158, 11));
            string stateLabel = st.Dgpu.State switch
            {
                "Active" => Loc.T("ll_dgpu_active"),
                "Inactive" => Loc.T("ll_dgpu_inactive"),
                "PoweredOff" => Loc.T("ll_dgpu_off"),
                _ => st.Dgpu.State
            };
            LlDgpuStatusText.Text = string.IsNullOrWhiteSpace(st.Dgpu.Pstate)
                ? stateLabel
                : $"{stateLabel} ({st.Dgpu.Pstate})";
            LlDgpuDropBtn.IsEnabled = st.Dgpu.Available;

            // GPU OC
            LlGpuOcToggle.IsEnabled = st.GpuOc.Supported;
            LlGpuOcGearBtn.IsEnabled = st.GpuOc.Supported;
            LlGpuOcToggle.IsOn = st.GpuOc.Enabled;

            // Other
            LlMicToggle.IsEnabled = st.MicSupported;
            LlMicToggle.IsOn = st.MicMuted == false;

            LlKbdLightCombo.IsEnabled = st.KeyboardBacklightSupported;
            LlKbdLightCombo.SelectedValue = st.KeyboardBacklight;

            LlPanelLogoToggle.IsEnabled = st.PanelLogoSupported;
            LlPanelLogoToggle.IsOn = st.PanelLogoEnabled == true;

            // Input Locks
            LlTpLockToggle.IsEnabled = st.TouchpadLockSupported;
            LlTpLockToggle.IsOn = st.TouchpadLocked == true;

            LlFnLockToggle.IsEnabled = st.FnLockSupported;
            LlFnLockToggle.IsOn = st.FnLocked == true;

            LlWinLockToggle.IsEnabled = st.WinKeyLockSupported;
            LlWinLockToggle.IsOn = st.WinKeyLocked == true;
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void RenderAsus(OemHardwareStatus hub)
    {
        _suppressEvents = true;
        try
        {
            RenderRefreshRates(AsusRefreshRatePanel, AsusDisplayInfoText, hub.Display);
            var asus = hub.Asus;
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
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadAllAsync();

    private async void RefreshRateBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not uint hz) return;
        await RunActionAsync(Loc.T("hw_display_title"), async () =>
        {
            var updated = await WinTuneCoreBridge.Instance.SetDisplayRefreshRateAsync(hz);
            if (_lenovo is not null) _lenovo.Display = updated;
            if (_asusHub is not null) _asusHub.Display = updated;
            RenderCurrentView();
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_display_title"), $"{updated.Width}×{updated.Height} @ {updated.CurrentHz} Hz");
        });
    }

    // --- Lenovo Handlers ---

    private void LlCustomGearBtn_Click(object sender, RoutedEventArgs e)
    {
        var win = new LenovoCustomModeWindow();
        win.Closed += (_, _) => _ = LoadAllAsync();
        win.Activate();
    }

    private async void LlPowerModeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlPowerModeCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_power_mode"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetPowerModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_power_mode"), mode);
        });
    }

    private async void LlBatModeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlBatModeCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_bat_mode"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetBatteryModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_bat_mode"), mode);
        });
    }

    private async void LlNightChargeToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlNightChargeToggle.IsOn;
        await RunActionAsync(Loc.T("ll_night_charge"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetBatteryNightChargeAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_night_charge"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void LlAlwaysUsbCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlAlwaysUsbCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_always_usb"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetAlwaysOnUsbAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_always_usb"), mode);
        });
    }

    private async void LlInstantBootCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlInstantBootCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_instant_boot"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetInstantBootAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_instant_boot"), mode);
        });
    }

    private async void LlFlipBootToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlFlipBootToggle.IsOn;
        await RunActionAsync(Loc.T("ll_flip_boot"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetFlipToBootAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_flip_boot"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void LenovoOverdriveToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LenovoOverdriveToggle.IsOn;
        await RunActionAsync(Loc.T("ll_overdrive"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetOverdriveAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_overdrive"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void TurnOffMonitorsBtn_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            await WinTuneCoreBridge.Instance.TurnOffMonitorsAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("ll_turn_off_mon"), ex.Message);
        }
    }

    private async void LlHybridCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlHybridCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_gpu_mode"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetHybridModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Warning, Loc.T("ll_gpu_mode"), $"{mode} — {Loc.T("need_reboot")}");
        });
    }

    private async void LlDgpuRestart_Click(object sender, RoutedEventArgs e)
    {
        await RunActionAsync(Loc.T("ll_dgpu_restart"), async () =>
        {
            string msg = await WinTuneCoreBridge.Instance.DgpuRestartAsync();
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_dgpu_title"), msg);
            await LoadAllAsync();
        });
    }

    private async void LlDgpuKill_Click(object sender, RoutedEventArgs e)
    {
        await RunActionAsync(Loc.T("ll_dgpu_kill"), async () =>
        {
            uint killed = await WinTuneCoreBridge.Instance.DgpuKillAppsAsync();
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_dgpu_title"), $"Killed {killed} app(s)");
            await LoadAllAsync();
        });
    }

    private async void LlGpuOcToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _lenovo is null) return;
        bool next = LlGpuOcToggle.IsOn;
        await RunActionAsync(Loc.T("ll_gpu_oc"), async () =>
        {
            var res = await WinTuneCoreBridge.Instance.LenovoSetGpuOcAsync(
                next,
                _lenovo.GpuOc.CoreDeltaMhz,
                _lenovo.GpuOc.MemoryDeltaMhz);
            _lenovo.GpuOc = res;
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_gpu_oc"), next ? Loc.T("on") : "Reset 0 MHz");
        });
    }

    private async void LlGpuOcGearBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_lenovo is null) return;
        var coreSlider = new Slider { Minimum = 0, Maximum = _lenovo.GpuOc.MaxCoreDeltaMhz, StepFrequency = 10, Value = _lenovo.GpuOc.CoreDeltaMhz };
        var coreLabel = new TextBlock { Text = $"+{_lenovo.GpuOc.CoreDeltaMhz} MHz", FontWeight = Microsoft.UI.Text.FontWeights.SemiBold };
        coreSlider.ValueChanged += (_, args) => coreLabel.Text = $"+{(int)Math.Round(args.NewValue)} MHz";

        var memSlider = new Slider { Minimum = 0, Maximum = _lenovo.GpuOc.MaxMemoryDeltaMhz, StepFrequency = 25, Value = _lenovo.GpuOc.MemoryDeltaMhz };
        var memLabel = new TextBlock { Text = $"+{_lenovo.GpuOc.MemoryDeltaMhz} MHz", FontWeight = Microsoft.UI.Text.FontWeights.SemiBold };
        memSlider.ValueChanged += (_, args) => memLabel.Text = $"+{(int)Math.Round(args.NewValue)} MHz";

        var panel = new StackPanel { Spacing = 12, MinWidth = 340 };
        panel.Children.Add(new TextBlock { Text = Loc.T("ll_gpu_oc_warn"), TextWrapping = TextWrapping.Wrap, FontSize = 12 });
        panel.Children.Add(new TextBlock { Text = Loc.T("ll_gpu_oc_core") });
        panel.Children.Add(coreSlider);
        panel.Children.Add(coreLabel);
        panel.Children.Add(new TextBlock { Text = Loc.T("ll_gpu_oc_mem") });
        panel.Children.Add(memSlider);
        panel.Children.Add(memLabel);

        var dlg = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = Loc.T("ll_gpu_oc_dialog_title"),
            Content = panel,
            PrimaryButtonText = Loc.T("cm_save"),
            SecondaryButtonText = Loc.T("cm_reset_default"),
            CloseButtonText = Loc.T("bw_confirm_cancel"),
            DefaultButton = ContentDialogButton.Close
        };

        var result = await dlg.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            await RunActionAsync(Loc.T("ll_gpu_oc"), async () =>
            {
                var updated = await WinTuneCoreBridge.Instance.LenovoSetGpuOcAsync(
                    true, (int)Math.Round(coreSlider.Value), (int)Math.Round(memSlider.Value));
                _lenovo.GpuOc = updated;
                RenderLenovo(_lenovo);
                UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_gpu_oc"), $"+{updated.CoreDeltaMhz} / +{updated.MemoryDeltaMhz} MHz");
            });
        }
        else if (result == ContentDialogResult.Secondary)
        {
            await RunActionAsync(Loc.T("ll_gpu_oc"), async () =>
            {
                var updated = await WinTuneCoreBridge.Instance.LenovoSetGpuOcAsync(false, 0, 0);
                _lenovo.GpuOc = updated;
                RenderLenovo(_lenovo);
                UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_gpu_oc"), "0 MHz");
            });
        }
    }

    private async void LlMicToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool muted = !LlMicToggle.IsOn;
        await RunActionAsync(Loc.T("ll_mic"), async () =>
        {
            await WinTuneCoreBridge.Instance.SetMicrophoneMutedAsync(muted);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_mic"), muted ? Loc.T("off") : Loc.T("on"));
        });
    }

    private async void LlKbdLightCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || LlKbdLightCombo.SelectedValue is not string mode) return;
        await RunActionAsync(Loc.T("ll_kbd_light"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetKeyboardBacklightAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_kbd_light"), mode);
        });
    }

    private async void LlPanelLogoToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlPanelLogoToggle.IsOn;
        await RunActionAsync(Loc.T("ll_panel_logo"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetPanelLogoAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_panel_logo"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void LlTpLockToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlTpLockToggle.IsOn;
        await RunActionAsync(Loc.T("ll_tp_lock"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetTouchpadLockAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_tp_lock"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void LlFnLockToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlFnLockToggle.IsOn;
        await RunActionAsync(Loc.T("ll_fn_lock"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetFnLockAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_fn_lock"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    private async void LlWinLockToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = LlWinLockToggle.IsOn;
        await RunActionAsync(Loc.T("ll_win_lock"), async () =>
        {
            await WinTuneCoreBridge.Instance.LenovoSetWinKeyLockAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ll_win_lock"), next ? Loc.T("on") : Loc.T("off"));
        });
    }

    // --- ASUS Handlers ---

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
        await RunActionAsync(Loc.T("hw_asus_title"), async () =>
        {
            uint applied = await WinTuneCoreBridge.Instance.AsusSetBatteryLimitAsync(limit);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_bat_limit"), $"{applied}%");
            await LoadAllAsync();
        });
    }

    private async void AsusPerfBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string mode) return;
        await RunActionAsync(Loc.T("hw_asus_title"), async () =>
        {
            string applied = await WinTuneCoreBridge.Instance.AsusSetPerformanceModeAsync(mode);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_perf"), applied);
            await LoadAllAsync();
        });
    }

    private async void AsusEcoToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = AsusEcoToggle.IsOn;
        await RunActionAsync(Loc.T("hw_asus_eco"), async () =>
        {
            bool applied = await WinTuneCoreBridge.Instance.AsusSetGpuEcoAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_asus_eco"), applied ? Loc.T("on") : Loc.T("off"));
            await LoadAllAsync();
        });
    }

    private async void AsusOverdriveToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        bool next = AsusOverdriveToggle.IsOn;
        await RunActionAsync(Loc.T("hw_overdrive"), async () =>
        {
            bool applied = await WinTuneCoreBridge.Instance.AsusSetOverdriveAsync(next);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("hw_overdrive"), applied ? Loc.T("on") : Loc.T("off"));
            await LoadAllAsync();
        });
    }

    private async void InstallToolBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string wingetId) return;
        btn.IsEnabled = false;
        await RunActionAsync(wingetId, async () =>
        {
            string msg = await WinTuneCoreBridge.Instance.InstallOemToolWingetAsync(wingetId);
            UiHelpers.Notify(InfoBarSeverity.Success, wingetId, msg);
        });
        btn.IsEnabled = true;
    }

    private async Task RunActionAsync(string title, Func<Task> action)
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
            await LoadAllAsync();
        }
        finally
        {
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
        }
    }
}
