using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Pages;

public sealed class PowerPlanRowVm
{
    public PowerPlanInfo Plan { get; }
    public bool CanActivate => !Plan.IsActive;
    public string ActiveLabel { get; }
    public string ActivateLabel { get; }

    public PowerPlanRowVm(PowerPlanInfo plan)
    {
        Plan = plan;
        ActiveLabel = Loc.T("tw_plan_active");
        ActivateLabel = Loc.T("tw_plan_activate");
    }
}

public sealed class TweakRowVm
{
    public TweakItem Item { get; }
    public string DisplayName { get; }
    public string DisplayDesc { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string NeedAdminLabel { get; }
    public string NeedRebootLabel { get; }
    public string OnLabel { get; }
    public string OffLabel { get; }
    public string RegistrySummary => $"{Item.RegistryKey} \\ {Item.ValueName}";

    public TweakRowVm(TweakItem item)
    {
        Item = item;
        DisplayName = Loc.TranslateTweakName(item.Id, item.Name);
        DisplayDesc = Loc.TranslateTweakDesc(item.Id, item.Description);
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(item.RiskLevel);
        NeedAdminLabel = Loc.T("need_admin");
        NeedRebootLabel = Loc.T("need_reboot");
        OnLabel = Loc.T("applied_state");
        OffLabel = Loc.T("default_state");
    }
}

public sealed class GpuPrefRowVm
{
    public AppGpuPreference Item { get; }
    public string PrefLabel { get; }
    public string RemoveLabel { get; }

    public GpuPrefRowVm(AppGpuPreference item)
    {
        Item = item;
        PrefLabel = UiHelpers.TranslateGpuPreference(item.Preference);
        RemoveLabel = Loc.T("tw_gpu_remove");
    }
}

public sealed partial class TweaksPage : Page
{
    private bool _suppressEvents;
    private List<PowerPlanInfo> _plans = new();
    private List<TweakItem> _tweaks = new();
    private List<AppGpuPreference> _gpus = new();

    public TweaksPage()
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
        TitleText.Text = Loc.T("tw_title");
        SubtitleText.Text = Loc.T("tw_subtitle");
        RestorePointCheck.Content = Loc.T("tw_rp_check");
        RefreshButton.Content = Loc.T("btn_refresh");

        PresetsTitleText.Text = Loc.T("tw_presets_title");
        OfficeTitleText.Text = Loc.T("tw_office_title");
        OfficeDescText.Text = Loc.T("tw_office_desc");
        OfficeBtn.Content = Loc.T("tw_office_btn");
        GamingTitleText.Text = Loc.T("tw_gaming_title");
        GamingDescText.Text = Loc.T("tw_gaming_desc");
        GamingBtn.Content = Loc.T("tw_gaming_btn");
        DefaultTitleText.Text = Loc.T("tw_default_title");
        DefaultDescText.Text = Loc.T("tw_default_desc");
        DefaultBtn.Content = Loc.T("tw_default_btn");

        PlansTitleText.Text = Loc.T("tw_plans_title");
        TweaksTitleText.Text = Loc.T("tw_list_title");
        CatAll.Text = Loc.T("tw_cat_all");
        CatPerf.Text = Loc.T("tw_cat_perf");
        CatPrivacy.Text = Loc.T("tw_cat_privacy");
        CatUx.Text = Loc.T("tw_cat_ux");
        CatPower.Text = Loc.T("tw_cat_power");
        GpuTitleText.Text = Loc.T("tw_gpu_title");
        GpuSubText.Text = Loc.T("tw_gpu_sub");
        GpuExePathBox.PlaceholderText = Loc.T("tw_gpu_ph");
        BrowseGpuExeButton.Content = Loc.T("tw_gpu_browse");
        GpuOptHigh.Content = Loc.T("gpu_high");
        GpuOptSave.Content = Loc.T("gpu_save");
        GpuOptDef.Content = Loc.T("gpu_default");
        AddGpuPrefButton.Content = Loc.T("tw_gpu_add");
        GpuEmptyText.Text = Loc.T("tw_gpu_empty");

        BindAll();
    }

    private void BindAll()
    {
        _suppressEvents = true;
        try
        {
            PowerPlansControl.ItemsSource = _plans.Select(p => new PowerPlanRowVm(p)).ToList();

            IEnumerable<TweakItem> filtered = _tweaks;
            if (TweakCategorySelector.SelectedItem == CatPerf)
                filtered = _tweaks.Where(t => t.Category == "Performance");
            else if (TweakCategorySelector.SelectedItem == CatPrivacy)
                filtered = _tweaks.Where(t => t.Category == "Privacy");
            else if (TweakCategorySelector.SelectedItem == CatUx)
                filtered = _tweaks.Where(t => t.Category == "UxExplorer");
            else if (TweakCategorySelector.SelectedItem == CatPower)
                filtered = _tweaks.Where(t => t.Category == "PowerGpu");

            TweaksControl.ItemsSource = filtered.Select(t => new TweakRowVm(t)).ToList();
            var gpuRows = _gpus.Select(g => new GpuPrefRowVm(g)).ToList();
            GpuPrefsControl.ItemsSource = gpuRows;
            GpuEmptyText.Visibility = gpuRows.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void TweakCategorySelector_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (!IsLoaded) return;
        BindAll();
    }

    private async Task LoadAllAsync()
    {
        RefreshButton.IsEnabled = false;
        try
        {
            var plansTask = WinTuneCoreBridge.Instance.ListPowerPlansAsync();
            var tweaksTask = WinTuneCoreBridge.Instance.ListTweaksAsync();
            var gpuTask = WinTuneCoreBridge.Instance.ListAppGpuPreferencesAsync();
            await Task.WhenAll(plansTask, tweaksTask, gpuTask);

            _plans = plansTask.Result;
            _tweaks = tweaksTask.Result;
            _gpus = gpuTask.Result;
            BindAll();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("tw_title"), ex.Message);
        }
        finally
        {
            RefreshButton.IsEnabled = true;
        }
    }

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadAllAsync();

    private async void PresetButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string preset) return;
        btn.IsEnabled = false;
        try
        {
            bool createRp = RestorePointCheck.IsChecked == true;
            PresetApplyResponse res = await WinTuneCoreBridge.Instance.ApplyTweakPresetAsync(preset, createRp);
            UiHelpers.Notify(
                res.Summary.Failed > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success,
                preset,
                $"OK: {res.Summary.Succeeded}, Error: {res.Summary.Failed}, Skip: {res.Summary.Skipped}");
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, preset, ex.Message);
        }
        finally
        {
            btn.IsEnabled = true;
        }
    }

    private async void ActivatePlanButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string guid) return;
        btn.IsEnabled = false;
        try
        {
            await WinTuneCoreBridge.Instance.SetPowerPlanAsync(guid);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("tw_plans_title"), guid);
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("tw_plans_title"), ex.Message);
            btn.IsEnabled = true;
        }
    }

    private async void TweakToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        if (sender is not ToggleSwitch sw || sw.Tag is not string tweakId) return;

        bool enable = sw.IsOn;
        sw.IsEnabled = false;
        try
        {
            bool createRp = RestorePointCheck.IsChecked == true;
            await WinTuneCoreBridge.Instance.ApplySingleTweakAsync(tweakId, enable, createRp);
            UiHelpers.Notify(InfoBarSeverity.Success, tweakId, enable ? Loc.T("applied_state") : Loc.T("default_state"));
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            _suppressEvents = true;
            sw.IsOn = !enable;
            _suppressEvents = false;
            UiHelpers.Notify(InfoBarSeverity.Error, tweakId, ex.Message);
        }
        finally
        {
            sw.IsEnabled = true;
        }
    }

    private async void BrowseGpuExeButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            var picker = new global::Windows.Storage.Pickers.FileOpenPicker();
            picker.FileTypeFilter.Add(".exe");
            picker.SuggestedStartLocation = global::Windows.Storage.Pickers.PickerLocationId.ComputerFolder;
            if (MainWindow.MainWindowHandle != IntPtr.Zero)
            {
                WinRT.Interop.InitializeWithWindow.Initialize(picker, MainWindow.MainWindowHandle);
            }
            var file = await picker.PickSingleFileAsync();
            if (file is not null)
            {
                GpuExePathBox.Text = file.Path;
            }
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("tw_gpu_browse"), ex.Message);
        }
    }

    private async void AddGpuPrefButton_Click(object sender, RoutedEventArgs e)
    {
        string path = GpuExePathBox.Text?.Trim() ?? string.Empty;
        if (string.IsNullOrEmpty(path)) return;
        string pref = (GpuPrefCombo.SelectedItem as ComboBoxItem)?.Tag?.ToString() ?? "HighPerformance";

        AddGpuPrefButton.IsEnabled = false;
        try
        {
            await WinTuneCoreBridge.Instance.SetAppGpuPreferenceAsync(path, pref);
            GpuExePathBox.Text = string.Empty;
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("tw_gpu_title"), $"{path} → {UiHelpers.TranslateGpuPreference(pref)}");
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("tw_gpu_title"), ex.Message);
        }
        finally
        {
            AddGpuPrefButton.IsEnabled = true;
        }
    }

    private async void RemoveGpuPrefButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string exePath) return;
        btn.IsEnabled = false;
        try
        {
            await WinTuneCoreBridge.Instance.RemoveAppGpuPreferenceAsync(exePath);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("tw_gpu_remove"), exePath);
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("tw_gpu_remove"), ex.Message);
            btn.IsEnabled = true;
        }
    }
}
