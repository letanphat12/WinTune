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

public sealed class BloatwareRowVm
{
    public AppxPackageItem Item { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string ProtectedLabel { get; }
    public string UninstallLabel { get; }
    public string VersionDisplay { get; }
    public string DescriptionDisplay { get; }
    public bool CanUninstall => !Item.IsProtected;

    public BloatwareRowVm(AppxPackageItem item)
    {
        Item = item;
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(item.RiskLevel);
        ProtectedLabel = Loc.T("protected_whitelist");
        UninstallLabel = Loc.T("bw_uninstall");
        VersionDisplay = string.IsNullOrWhiteSpace(item.Version) ? string.Empty : $"v{item.Version}";
        DescriptionDisplay = Loc.TranslateAppxDesc(item.Name, item.IsProtected, item.Description);
    }
}

public sealed partial class BloatwarePage : Page
{
    private List<AppxPackageItem> _packages = new();

    public BloatwarePage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        Loc.LanguageChanged += OnLanguageChanged;
        ApplyLocalization();
        _ = LoadPackagesAsync();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        Loc.LanguageChanged -= OnLanguageChanged;
        base.OnNavigatedFrom(e);
    }

    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(ApplyLocalization);

    private void ApplyLocalization()
    {
        TitleText.Text = Loc.T("bw_title");
        SubtitleText.Text = Loc.T("bw_subtitle");
        RestorePointCheck.Content = Loc.T("ss_rp_check");
        RefreshButton.Content = Loc.T("btn_refresh");
        OnlyBloatCheck.Content = Loc.T("bw_only_bloat");
        SearchBox.PlaceholderText = Loc.T("bw_search_ph");
        EmptyStateText.Text = Loc.T("bw_empty");
        ApplyFilter();
    }

    private async Task LoadPackagesAsync()
    {
        RefreshButton.IsEnabled = false;
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;

        try
        {
            _packages = await WinTuneCoreBridge.Instance.ListAppxPackagesAsync();
            ApplyFilter();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("bw_title"), ex.Message);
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
        if (PackageListView is null || EmptyStateText is null) return;

        bool onlyBloat = OnlyBloatCheck?.IsChecked == true;
        string q = SearchBox?.Text?.Trim().ToLowerInvariant() ?? string.Empty;

        var filtered = _packages
            .Where(p => !onlyBloat || p.IsCuratedBloat)
            .Where(p => string.IsNullOrEmpty(q)
                || p.DisplayName.ToLowerInvariant().Contains(q)
                || p.Name.ToLowerInvariant().Contains(q)
                || p.PackageFullName.ToLowerInvariant().Contains(q)
                || p.Description.ToLowerInvariant().Contains(q))
            .Select(p => new BloatwareRowVm(p))
            .ToList();

        PackageListView.ItemsSource = filtered;
        EmptyStateText.Visibility = filtered.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private void FilterControl_Changed(object sender, RoutedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void SearchBox_TextChanged(object sender, TextChangedEventArgs e)
    {
        if (!IsLoaded) return;
        ApplyFilter();
    }

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadPackagesAsync();

    private async void UninstallButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not AppxPackageItem item) return;
        if (item.IsProtected) return;

        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = Loc.T("bw_confirm_title"),
            Content = $"{item.DisplayName}\n{item.PackageFullName}",
            PrimaryButtonText = Loc.T("bw_uninstall"),
            CloseButtonText = Loc.T("bw_confirm_cancel"),
            DefaultButton = ContentDialogButton.Close
        };

        var result = await dialog.ShowAsync();
        if (result != ContentDialogResult.Primary) return;

        btn.IsEnabled = false;
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;

        try
        {
            await WinTuneCoreBridge.Instance.RemoveAppxPackageAsync(
                item.PackageFullName,
                item.Name,
                RestorePointCheck.IsChecked == true);
            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("bw_uninstall"), item.DisplayName);
            await LoadPackagesAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, item.DisplayName, ex.Message);
            btn.IsEnabled = true;
        }
        finally
        {
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
        }
    }
}
