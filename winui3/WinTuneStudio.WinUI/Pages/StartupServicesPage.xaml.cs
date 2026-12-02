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

public sealed class StartupRowVm
{
    public StartupItem Item { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string SourceLabel { get; }
    public string ImpactNoteDisplay { get; }
    public string OnLabel { get; }
    public string OffLabel { get; }

    public StartupRowVm(StartupItem item)
    {
        Item = item;
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(item.RiskLevel);
        SourceLabel = UiHelpers.TranslateStartupSource(item.Source);
        ImpactNoteDisplay = Loc.TranslateStartupImpact(item.ImpactNote);
        OnLabel = Loc.T("on");
        OffLabel = Loc.T("off");
    }
}

public sealed class ServiceRowVm
{
    public ServiceItem Item { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string StatusLabel { get; }
    public string DescriptionDisplay { get; }
    public string ProtectedLabel { get; }
    public string ModeAutoLabel { get; }
    public string ModeManualLabel { get; }
    public string ModeDisabledLabel { get; }
    public bool CanModify => !Item.Protected && Item.StartMode != "Unknown";

    public ServiceRowVm(ServiceItem item)
    {
        Item = item;
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(item.RiskLevel);
        StatusLabel = UiHelpers.TranslateServiceStatus(item.Status);
        DescriptionDisplay = Loc.TranslateServiceDesc(item.Name, item.Description);
        ProtectedLabel = Loc.T("protected_whitelist");
        ModeAutoLabel = Loc.T("mode_auto");
        ModeManualLabel = Loc.T("mode_manual");
        ModeDisabledLabel = Loc.T("mode_disabled");
    }
}

public sealed partial class StartupServicesPage : Page
{
    private List<StartupItem> _startups = new();
    private List<ServiceItem> _services = new();
    private bool _suppressEvents;

    public StartupServicesPage()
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
        TitleText.Text = Loc.T("ss_title");
        SubtitleText.Text = Loc.T("ss_subtitle");
        RestorePointCheck.Content = Loc.T("ss_rp_check");
        RefreshButton.Content = Loc.T("btn_refresh");
        TabStartup.Text = Loc.T("ss_tab_startup");
        TabServices.Text = Loc.T("ss_tab_services");
        SearchBox.PlaceholderText = Loc.T("ss_search_ph");
        EmptyStateText.Text = Loc.T("ss_empty");
        ApplyFilter();
    }

    private async Task LoadAllAsync()
    {
        RefreshButton.IsEnabled = false;
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;

        try
        {
            var startupsTask = WinTuneCoreBridge.Instance.ListStartupItemsAsync();
            var servicesTask = WinTuneCoreBridge.Instance.ListServicesAsync();
            await Task.WhenAll(startupsTask, servicesTask);

            _startups = startupsTask.Result;
            _services = servicesTask.Result;
            ApplyFilter();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("ss_title"), ex.Message);
        }
        finally
        {
            RefreshButton.IsEnabled = true;
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
        }
    }

    private void ApplyFilter()
    {
        string q = SearchBox.Text?.Trim().ToLowerInvariant() ?? string.Empty;
        bool isStartup = ModeSelector.SelectedItem == TabStartup;

        _suppressEvents = true;
        try
        {
            if (isStartup)
            {
                StartupListView.Visibility = Visibility.Visible;
                ServiceListView.Visibility = Visibility.Collapsed;

                var filtered = _startups
                    .Where(s => string.IsNullOrEmpty(q)
                        || s.Name.ToLowerInvariant().Contains(q)
                        || s.Command.ToLowerInvariant().Contains(q)
                        || s.ImpactNote.ToLowerInvariant().Contains(q))
                    .Select(s => new StartupRowVm(s))
                    .ToList();

                StartupListView.ItemsSource = filtered;
                EmptyStateText.Visibility = filtered.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            }
            else
            {
                StartupListView.Visibility = Visibility.Collapsed;
                ServiceListView.Visibility = Visibility.Visible;

                var filtered = _services
                    .Where(s => string.IsNullOrEmpty(q)
                        || s.Name.ToLowerInvariant().Contains(q)
                        || s.DisplayName.ToLowerInvariant().Contains(q)
                        || s.Description.ToLowerInvariant().Contains(q))
                    .Select(s => new ServiceRowVm(s))
                    .ToList();

                ServiceListView.ItemsSource = filtered;
                EmptyStateText.Visibility = filtered.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            }
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void ModeSelector_SelectionChanged(SelectorBar sender, SelectorBarSelectionChangedEventArgs args)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e) => ApplyFilter();

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadAllAsync();

    private async void StartupToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents) return;
        if (sender is not ToggleSwitch sw || sw.Tag is not string id) return;

        bool targetState = sw.IsOn;
        sw.IsEnabled = false;
        try
        {
            bool createRp = RestorePointCheck.IsChecked == true;
            await WinTuneCoreBridge.Instance.ToggleStartupItemAsync(id, targetState, createRp);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("ss_tab_startup"), targetState ? Loc.T("on") : Loc.T("off"));
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            _suppressEvents = true;
            sw.IsOn = !targetState;
            _suppressEvents = false;
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("ss_tab_startup"), ex.Message);
        }
        finally
        {
            sw.IsEnabled = true;
        }
    }

    private async void ServiceModeCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents) return;
        if (sender is not ComboBox combo || combo.Tag is not string svcName) return;
        if (combo.SelectedValue is not string mode) return;

        combo.IsEnabled = false;
        try
        {
            bool createRp = RestorePointCheck.IsChecked == true;
            await WinTuneCoreBridge.Instance.SetServiceModeAsync(svcName, mode, createRp);
            UiHelpers.Notify(InfoBarSeverity.Success, svcName, UiHelpers.TranslateServiceStartMode(mode));
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, svcName, ex.Message);
            await LoadAllAsync();
        }
        finally
        {
            combo.IsEnabled = true;
        }
    }
}
