using System;
using System.Collections.Generic;
using System.Linq;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Navigation;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Pages;

public sealed class CleanerRowVm
{
    public JunkScanItem Item { get; }
    public bool Selected { get; set; }
    public string DisplayLabel { get; }
    public string DescriptionDisplay { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string SizeLabel { get; }
    public string FileCountLabel { get; }
    public string NeedAdminLabel { get; }
    public bool HasBrowserWarning => !string.IsNullOrWhiteSpace(Item.BrowserRunningWarning);
    public string BrowserWarning { get; }

    public CleanerRowVm(JunkScanItem item, bool? preserveSelected = null)
    {
        Item = item;
        Selected = preserveSelected ?? (item.TotalBytes > 0 && string.IsNullOrWhiteSpace(item.BrowserRunningWarning));
        DisplayLabel = Loc.TranslateCleanerLabel(item.Category, item.Label);
        DescriptionDisplay = Loc.TranslateCleanerDesc(item.Category, item.Description);
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(item.RiskLevel);
        SizeLabel = UiHelpers.FormatBytes(item.TotalBytes);
        FileCountLabel = $"{UiHelpers.FormatNumber(item.FileCount)} {Loc.T("files_unit")}";
        NeedAdminLabel = Loc.T("need_admin");
        BrowserWarning = Loc.TranslateBrowserWarning(item.BrowserRunningWarning);
    }
}

public sealed partial class CleanerPage : Page
{
    private List<JunkScanItem> _scannedItems = new();
    private List<CleanerRowVm> _rows = new();

    public CleanerPage()
    {
        InitializeComponent();
    }

    protected override void OnNavigatedTo(NavigationEventArgs e)
    {
        base.OnNavigatedTo(e);
        Loc.LanguageChanged += OnLanguageChanged;
        ApplyLocalization();
    }

    protected override void OnNavigatedFrom(NavigationEventArgs e)
    {
        Loc.LanguageChanged -= OnLanguageChanged;
        base.OnNavigatedFrom(e);
    }

    private void OnLanguageChanged() => DispatcherQueue.TryEnqueue(ApplyLocalization);

    private void ApplyLocalization()
    {
        TitleText.Text = Loc.T("cl_title");
        SubtitleText.Text = Loc.T("cl_subtitle");
        CancelButton.Content = Loc.T("cl_cancel");
        ScanButton.Content = Loc.T("cl_scan");
        CleanButton.Content = Loc.T("cl_clean");
        EmptyText.Text = Loc.T("cl_empty");

        if (_rows.Count > 0)
        {
            _rows = _rows.Select(r => new CleanerRowVm(r.Item, r.Selected)).ToList();
            CategoriesListView.ItemsSource = _rows;
        }
    }

    private void SetBusy(bool busy)
    {
        ScanButton.IsEnabled = !busy;
        CleanButton.IsEnabled = !busy && _rows.Count > 0;
        CancelButton.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
        OperationProgress.Visibility = busy ? Visibility.Visible : Visibility.Collapsed;
    }

    private async void ScanButton_Click(object sender, RoutedEventArgs e)
    {
        SetBusy(true);
        SummaryBanner.IsOpen = false;
        try
        {
            _scannedItems = await WinTuneCoreBridge.Instance.ScanJunkCategoriesAsync();
            _rows = _scannedItems.Select(i => new CleanerRowVm(i)).ToList();

            CategoriesListView.ItemsSource = _rows;
            EmptyPanel.Visibility = _rows.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
            CategoriesListView.Visibility = _rows.Count > 0 ? Visibility.Visible : Visibility.Collapsed;

            ulong totalBytes = 0;
            ulong totalFiles = 0;
            foreach (var item in _scannedItems)
            {
                totalBytes += item.TotalBytes;
                totalFiles += item.FileCount;
            }

            SummaryBanner.Severity = InfoBarSeverity.Informational;
            SummaryBanner.Title = Loc.T("cl_dryrun_title");
            SummaryBanner.Message = $"{UiHelpers.FormatBytes(totalBytes)} ({UiHelpers.FormatNumber(totalFiles)} {Loc.T("files_unit")})";
            SummaryBanner.IsOpen = true;
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("cl_title"), ex.Message);
        }
        finally
        {
            SetBusy(false);
        }
    }

    private async void CleanButton_Click(object sender, RoutedEventArgs e)
    {
        List<string> selected = _rows.Where(r => r.Selected).Select(r => r.Item.Category).ToList();
        if (selected.Count == 0)
        {
            UiHelpers.Notify(InfoBarSeverity.Warning, Loc.T("cl_none_sel"), Loc.T("cl_none_sel_msg"));
            return;
        }

        SetBusy(true);
        try
        {
            CleanReport report = await WinTuneCoreBridge.Instance.CleanJunkCategoriesAsync(_scannedItems, selected);
            string msg = $"{UiHelpers.FormatNumber(report.DeletedFiles)} {Loc.T("files_unit")} • {UiHelpers.FormatBytes(report.FreedBytes)}";

            SummaryBanner.Severity = report.Errors.Count > 0 ? InfoBarSeverity.Warning : InfoBarSeverity.Success;
            SummaryBanner.Title = Loc.T("cl_done_title");
            SummaryBanner.Message = msg;
            SummaryBanner.IsOpen = true;

            UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("cl_done_title"), msg);

            _scannedItems = await WinTuneCoreBridge.Instance.ScanJunkCategoriesAsync();
            _rows = _scannedItems.Select(i => new CleanerRowVm(i)).ToList();
            CategoriesListView.ItemsSource = _rows;
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("cl_title"), ex.Message);
        }
        finally
        {
            SetBusy(false);
        }
    }

    private async void CancelButton_Click(object sender, RoutedEventArgs e)
    {
        try
        {
            await WinTuneCoreBridge.Instance.CancelCurrentOperationAsync();
            UiHelpers.Notify(InfoBarSeverity.Informational, Loc.T("cl_cancel"), Loc.T("cl_cancel"));
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("cl_cancel"), ex.Message);
        }
    }
}
