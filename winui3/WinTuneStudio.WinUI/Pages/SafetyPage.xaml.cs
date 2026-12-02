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

public sealed class ActionRowVm
{
    public ActionRecord Action { get; }
    public string DescriptionDisplay { get; }
    public string RiskLabel { get; }
    public SolidColorBrush RiskBg { get; }
    public SolidColorBrush RiskFg { get; }
    public string RbActionLabel { get; }
    public string RolledBackLabel { get; }
    public bool CanRollback => !Action.RolledBack;

    public ActionRowVm(ActionRecord action)
    {
        Action = action;
        DescriptionDisplay = Loc.TranslateActionDesc(action.Description);
        (RiskLabel, RiskBg, RiskFg) = UiHelpers.GetRiskStyle(action.RiskLevel);
        RbActionLabel = Loc.T("sf_rb_action");
        RolledBackLabel = Loc.T("sf_rolled_back");
    }
}

public sealed class SessionRowVm
{
    public SessionRecord Session { get; }
    public string TitleDisplay { get; }
    public string TimeLabel { get; }
    public string HasRpLabel { get; }
    public string RbSessionLabel { get; }
    public List<ActionRowVm> Actions { get; }
    public bool HasPendingActions => Actions.Any(a => a.CanRollback);
    public bool HasWarning => !string.IsNullOrWhiteSpace(Session.RestorePointWarning);
    public string WarningText => Session.RestorePointWarning ?? string.Empty;

    public SessionRowVm(SessionRecord session)
    {
        Session = session;
        TitleDisplay = Loc.TranslateSessionTitle(session.Title);
        TimeLabel = $"{UiHelpers.FormatTimestamp(session.CreatedAt)} • {session.Actions.Count} {Loc.T("sf_ops_unit")}";
        HasRpLabel = Loc.T("sf_has_rp");
        RbSessionLabel = Loc.T("sf_rb_session");
        Actions = session.Actions.Select(a => new ActionRowVm(a)).ToList();
    }
}

public sealed partial class SafetyPage : Page
{
    private List<SessionRecord> _sessions = new();

    public SafetyPage()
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
        TitleText.Text = Loc.T("sf_title");
        SubtitleText.Text = Loc.T("sf_subtitle");
        RefreshButton.Content = Loc.T("sf_refresh");
        RpTitleText.Text = Loc.T("sf_rp_title");
        RestoreDescBox.PlaceholderText = Loc.T("sf_rp_ph");
        RestoreDescBox.Text = Loc.T("sf_rp_default");
        CreateRestoreButton.Content = Loc.T("sf_rp_btn");
        PathsTitleText.Text = Loc.T("sf_paths_title");
        SessionsTitleText.Text = Loc.T("sf_sessions_title");
        EmptySessionsText.Text = Loc.T("sf_empty");

        var rows = _sessions.Select(s => new SessionRowVm(s)).ToList();
        SessionsControl.ItemsSource = rows;
        EmptySessionsText.Visibility = rows.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    private async Task LoadAllAsync()
    {
        RefreshButton.IsEnabled = false;
        try
        {
            var pathsTask = WinTuneCoreBridge.Instance.GetAppPathsAsync();
            var sessionsTask = WinTuneCoreBridge.Instance.ListAuditSessionsAsync();
            await Task.WhenAll(pathsTask, sessionsTask);

            BackupsPathText.Text = $"Backups: {pathsTask.Result.BackupsDir}";
            LedgerPathText.Text = $"Audit Ledger: {pathsTask.Result.AuditLedgerPath}";

            _sessions = sessionsTask.Result;
            var rows = _sessions.Select(s => new SessionRowVm(s)).ToList();
            SessionsControl.ItemsSource = rows;
            EmptySessionsText.Visibility = rows.Count == 0 ? Visibility.Visible : Visibility.Collapsed;
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("sf_title"), ex.Message);
        }
        finally
        {
            RefreshButton.IsEnabled = true;
        }
    }

    private void RefreshButton_Click(object sender, RoutedEventArgs e) => _ = LoadAllAsync();

    private async void CreateRestoreButton_Click(object sender, RoutedEventArgs e)
    {
        string desc = RestoreDescBox.Text?.Trim() ?? string.Empty;
        if (string.IsNullOrEmpty(desc)) desc = Loc.T("sf_rp_default");

        CreateRestoreButton.IsEnabled = false;
        try
        {
            RestorePointResult res = await WinTuneCoreBridge.Instance.CreateManualRestorePointAsync(desc);
            RestoreResultBar.Severity = res.Created ? InfoBarSeverity.Success : InfoBarSeverity.Warning;
            RestoreResultBar.Title = Loc.T("sf_rp_title");
            RestoreResultBar.Message = res.Created ? res.Description : $"{res.Warning} {res.Remediation}".Trim();
            RestoreResultBar.IsOpen = true;
            UiHelpers.Notify(RestoreResultBar.Severity, Loc.T("sf_rp_title"), RestoreResultBar.Message);
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("sf_rp_title"), ex.Message);
        }
        finally
        {
            CreateRestoreButton.IsEnabled = true;
        }
    }

    private async void RollbackSessionButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string sessionId) return;
        btn.IsEnabled = false;
        try
        {
            RollbackReport report = await WinTuneCoreBridge.Instance.RollbackSessionAsync(sessionId);
            ReportRollbackResult(Loc.T("sf_rb_session"), report);
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("sf_rb_session"), ex.Message);
            btn.IsEnabled = true;
        }
    }

    private async void RollbackActionButton_Click(object sender, RoutedEventArgs e)
    {
        if (sender is not Button btn || btn.Tag is not string actionId) return;
        btn.IsEnabled = false;
        try
        {
            RollbackReport report = await WinTuneCoreBridge.Instance.RollbackActionAsync(actionId);
            ReportRollbackResult(Loc.T("sf_rb_action"), report);
            await LoadAllAsync();
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("sf_rb_action"), ex.Message);
            btn.IsEnabled = true;
        }
    }

    private static void ReportRollbackResult(string title, RollbackReport report)
    {
        UiHelpers.Notify(
            report.Failed.Count == 0 ? InfoBarSeverity.Success : InfoBarSeverity.Warning,
            title,
            $"{report.Succeeded}/{report.TotalAttempted}" + (report.Failed.Count > 0 ? $" — {report.Failed[0].Error}" : string.Empty));
    }
}
