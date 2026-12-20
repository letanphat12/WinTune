using System;
using Microsoft.UI;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Windows.Graphics;
using Windows.UI;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Pages;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI;

public sealed partial class MainWindow : Window
{
    public static IntPtr MainWindowHandle { get; private set; }

    private readonly DispatcherTimer _toastTimer = new();
    private bool _isDark = true;
    private bool _suppressLang;
    private UacStatus? _uacStatus;
    private string _detectedOem = string.Empty;

    public MainWindow()
    {
        InitializeComponent();
        MainWindowHandle = WinRT.Interop.WindowNative.GetWindowHandle(this);

        ConfigureBackdropAndWindow();
        ApplyTheme(isDark: true);

        _suppressLang = true;
        LanguageCombo.SelectedValue = Loc.Code;
        _suppressLang = false;

        ApplyShellLocalization();
        Loc.LanguageChanged += () => DispatcherQueue.TryEnqueue(ApplyShellLocalization);

        UiHelpers.ToastRequested += OnToastRequested;
        _toastTimer.Interval = TimeSpan.FromSeconds(4.5);
        _toastTimer.Tick += (_, _) =>
        {
            _toastTimer.Stop();
            GlobalInfoBar.IsOpen = false;
        };

        NavView.SelectedItem = NavView.MenuItems[0];
        ContentFrame.Navigate(typeof(DashboardPage));

        _ = InitializeBackendAsync();
    }

    private void ConfigureBackdropAndWindow()
    {
        try
        {
            if (MicaController.IsSupported())
            {
                SystemBackdrop = new MicaBackdrop();
            }
            else if (DesktopAcrylicController.IsSupported())
            {
                SystemBackdrop = new DesktopAcrylicBackdrop();
            }
        }
        catch
        {
            // Software/VM fallback: continue without system backdrop.
        }

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(AppTitleBar);

        if (AppWindow is not null)
        {
            AppWindow.Resize(new SizeInt32(1360, 840));
            AppWindow.Changed += AppWindow_Changed;
        }
    }

    private void AppWindow_Changed(AppWindow sender, AppWindowChangedEventArgs args)
    {
        if (!args.DidSizeChange) return;
        int w = sender.Size.Width;
        int h = sender.Size.Height;
        if (w < 960 || h < 640)
        {
            sender.Resize(new SizeInt32(Math.Max(w, 960), Math.Max(h, 640)));
        }
    }

    private void ApplyTheme(bool isDark)
    {
        _isDark = isDark;
        RootGrid.RequestedTheme = isDark ? ElementTheme.Dark : ElementTheme.Light;
        ThemeText.Text = isDark ? Loc.T("theme_dark") : Loc.T("theme_light");
        ThemeIcon.Glyph = isDark ? "\uE708" : "\uE706";

        if (AppWindow?.TitleBar is not null)
        {
            var tb = AppWindow.TitleBar;
            tb.ButtonBackgroundColor = Colors.Transparent;
            tb.ButtonInactiveBackgroundColor = Colors.Transparent;
            tb.ButtonForegroundColor = isDark ? Colors.White : Color.FromArgb(255, 15, 23, 42);
        }
    }

    private void ApplyShellLocalization()
    {
        NavDashboard.Content = Loc.T("nav_dashboard");
        NavMemory.Content = Loc.T("nav_memory");
        NavStartup.Content = Loc.T("nav_startup");
        NavCleaner.Content = Loc.T("nav_cleaner");
        NavTweaks.Content = Loc.T("nav_tweaks");
        NavBloatware.Content = Loc.T("nav_bloatware");
        if (string.Equals(_detectedOem, "Lenovo", StringComparison.OrdinalIgnoreCase))
        {
            NavHardware.Visibility = Visibility.Visible;
            NavHardware.Content = Loc.T("nav_oem_lenovo");
        }
        else if (string.Equals(_detectedOem, "Asus", StringComparison.OrdinalIgnoreCase))
        {
            NavHardware.Visibility = Visibility.Visible;
            NavHardware.Content = Loc.T("nav_oem_asus");
        }
        else
        {
            NavHardware.Visibility = Visibility.Collapsed;
            if (ContentFrame.CurrentSourcePageType == typeof(HardwarePage))
            {
                NavView.SelectedItem = NavDashboard;
                ContentFrame.Navigate(typeof(DashboardPage));
            }
        }
        NavSafety.Content = Loc.T("nav_safety");

        ThemeText.Text = _isDark ? Loc.T("theme_dark") : Loc.T("theme_light");
        ElevateButton.Content = Loc.T("uac_elevate");

        if (_uacStatus is null)
        {
            AdminStatusText.Text = Loc.T("uac_checking");
        }
        else if (_uacStatus.IsAdmin)
        {
            AdminDot.Fill = new SolidColorBrush(Color.FromArgb(255, 16, 185, 129));
            AdminStatusText.Text = Loc.T("uac_admin");
            ElevateButton.Visibility = Visibility.Collapsed;
        }
        else
        {
            AdminDot.Fill = new SolidColorBrush(Color.FromArgb(255, 245, 158, 11));
            AdminStatusText.Text = Loc.T("uac_standard");
            ElevateButton.Visibility = _uacStatus.CanElevate ? Visibility.Visible : Visibility.Collapsed;
        }
    }

    private async System.Threading.Tasks.Task InitializeBackendAsync()
    {
        try
        {
            await WinTuneCoreBridge.Instance.InitializeAsync();
            _uacStatus = await WinTuneCoreBridge.Instance.GetUacStatusAsync();
            try
            {
                var specs = await WinTuneCoreBridge.Instance.GetSystemSpecsAsync();
                _detectedOem = specs.DetectedOem ?? string.Empty;
            }
            catch
            {
                _detectedOem = string.Empty;
            }
            DispatcherQueue.TryEnqueue(ApplyShellLocalization);
        }
        catch (Exception ex)
        {
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("init_err"), ex.Message);
        }
    }

    private void OnToastRequested(InfoBarSeverity severity, string title, string message)
    {
        DispatcherQueue.TryEnqueue(() =>
        {
            GlobalInfoBar.Severity = severity;
            GlobalInfoBar.Title = title;
            GlobalInfoBar.Message = message;
            GlobalInfoBar.IsOpen = true;
            _toastTimer.Stop();
            _toastTimer.Start();
        });
    }

    private void NavView_SelectionChanged(NavigationView sender, NavigationViewSelectionChangedEventArgs args)
    {
        if (args.SelectedItemContainer is not NavigationViewItem item) return;
        string? tag = item.Tag?.ToString();
        Type? target = tag switch
        {
            "Dashboard" => typeof(DashboardPage),
            "Memory" => typeof(MemoryPage),
            "StartupServices" => typeof(StartupServicesPage),
            "Cleaner" => typeof(CleanerPage),
            "Tweaks" => typeof(TweaksPage),
            "Bloatware" => typeof(BloatwarePage),
            "Hardware" => typeof(HardwarePage),
            "Safety" => typeof(SafetyPage),
            _ => null,
        };

        if (target is not null && ContentFrame.CurrentSourcePageType != target)
        {
            ContentFrame.Navigate(target);
        }
    }

    private void LanguageCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressLang) return;
        if (LanguageCombo.SelectedValue is string code)
        {
            Loc.SetLanguageByCode(code);
        }
    }

    private void ThemeToggleButton_Click(object sender, RoutedEventArgs e)
    {
        ApplyTheme(!_isDark);
    }

    private async void ElevateButton_Click(object sender, RoutedEventArgs e)
    {
        ElevateButton.IsEnabled = false;
        try
        {
            await WinTuneCoreBridge.Instance.RestartAsAdminAsync();
            Application.Current.Exit();
        }
        catch (Exception ex)
        {
            ElevateButton.IsEnabled = true;
            UiHelpers.Notify(InfoBarSeverity.Error, Loc.T("uac_elevate_err"), ex.Message);
        }
    }
}
