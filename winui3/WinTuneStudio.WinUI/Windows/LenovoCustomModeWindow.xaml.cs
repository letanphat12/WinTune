using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading.Tasks;
using Microsoft.UI;
using Microsoft.UI.Composition.SystemBackdrops;
using Microsoft.UI.Windowing;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Shapes;
using Windows.Foundation;
using Windows.Graphics;
using Windows.UI;
using WinTuneStudio.WinUI.Helpers;
using WinTuneStudio.WinUI.Models;
using WinTuneStudio.WinUI.Services;

namespace WinTuneStudio.WinUI.Windows;

public sealed partial class LenovoCustomModeWindow : Window
{
    private LenovoCustomModeState? _state;
    private LenovoCustomPresetDto? _activePreset;
    private bool _suppressEvents;
    private string _activeTab = "CPU";
    private readonly Slider[] _fanSliders = new Slider[10];
    private readonly TextBlock[] _fanLabels = new TextBlock[10];

    public LenovoCustomModeWindow()
    {
        InitializeComponent();

        try
        {
            if (MicaController.IsSupported()) SystemBackdrop = new MicaBackdrop();
        }
        catch { }

        ExtendsContentIntoTitleBar = true;
        SetTitleBar(CustomTitleBar);
        RootGrid.RequestedTheme = ElementTheme.Dark;
        if (AppWindow is not null)
        {
            AppWindow.Resize(new SizeInt32(980, 720));
            if (AppWindow.TitleBar is not null)
            {
                AppWindow.TitleBar.ButtonBackgroundColor = Colors.Transparent;
                AppWindow.TitleBar.ButtonInactiveBackgroundColor = Colors.Transparent;
                AppWindow.TitleBar.ButtonForegroundColor = Colors.White;
            }
        }

        ApplyLocalization();
        SelectTab("CPU");
        _ = LoadStateAsync();
    }

    private void ApplyLocalization()
    {
        Title = Loc.T("cm_title");
        WindowTitleText.Text = Loc.T("cm_title");
        PresetLabelText.Text = Loc.T("cm_preset_label");
        AddPresetText.Text = Loc.T("cm_add_preset");
        TabCpuText.Text = Loc.T("cm_tab_cpu");
        TabGpuText.Text = Loc.T("cm_tab_gpu");
        TabFanText.Text = Loc.T("cm_tab_fan");
        TabAdvText.Text = Loc.T("cm_tab_adv");
        FanCurveTitleText.Text = Loc.T("cm_fan_curve_title");
        FanCurveDescText.Text = Loc.T("cm_fan_curve_desc");
        FanResetText.Text = Loc.T("cm_reset_default");
        FanFullTitleText.Text = Loc.T("cm_fan_full_title");
        FanFullWarnText.Text = Loc.T("cm_fan_full_warn");
        AdvTitleText.Text = Loc.T("cm_adv_title");
        AdvDescText.Text = Loc.T("cm_adv_desc");
        LoadDefaultsDropBtn.Content = Loc.T("cm_load");
        LoadQuietItem.Text = Loc.T("hw_quiet");
        LoadBalancedItem.Text = Loc.T("hw_balanced");
        LoadPerfItem.Text = Loc.T("hw_performance");
        LoadFirmwareItem.Text = Loc.T("cm_reset_default");
        SaveBtn.Content = Loc.T("cm_save");
        SaveCloseBtn.Content = Loc.T("cm_save_close");
    }

    private void SelectTab(string tab)
    {
        _activeTab = tab;
        CpuPanel.Visibility = tab == "CPU" ? Visibility.Visible : Visibility.Collapsed;
        GpuPanel.Visibility = tab == "GPU" ? Visibility.Visible : Visibility.Collapsed;
        FanPanel.Visibility = tab == "Fan" ? Visibility.Visible : Visibility.Collapsed;
        AdvPanel.Visibility = tab == "Adv" ? Visibility.Visible : Visibility.Collapsed;

        HighlightTab(TabCpuBtn, tab == "CPU");
        HighlightTab(TabGpuBtn, tab == "GPU");
        HighlightTab(TabFanBtn, tab == "Fan");
        HighlightTab(TabAdvBtn, tab == "Adv");

        if (tab == "Fan") DrawFanCurve();
    }

    private static void HighlightTab(Button btn, bool active)
    {
        if (active && Application.Current.Resources.TryGetValue("AccentButtonStyle", out var res) && res is Style s)
            btn.Style = s;
        else
            btn.ClearValue(FrameworkElement.StyleProperty);
    }

    private void TabBtn_Click(object sender, RoutedEventArgs e)
    {
        if (sender is Button btn && btn.Tag is string tag) SelectTab(tag);
    }

    private async Task LoadStateAsync()
    {
        LoadingRing.IsActive = true;
        LoadingRing.Visibility = Visibility.Visible;
        ContentScroll.Visibility = Visibility.Collapsed;
        try
        {
            _state = await WinTuneCoreBridge.Instance.GetLenovoCustomModeAsync();
            BindAll();
        }
        catch (Exception ex)
        {
            ShowStatus(InfoBarSeverity.Error, Loc.T("cm_title"), ex.Message);
        }
        finally
        {
            LoadingRing.IsActive = false;
            LoadingRing.Visibility = Visibility.Collapsed;
            ContentScroll.Visibility = Visibility.Visible;
        }
    }

    private void BindAll()
    {
        if (_state is null) return;
        _suppressEvents = true;
        try
        {
            if (_state.VantageRunning || _state.LegionZoneRunning)
            {
                ShowStatus(InfoBarSeverity.Warning, "Lenovo Vantage / Legion Zone", Loc.T("ll_vantage_warn"));
            }
            else if (!string.IsNullOrWhiteSpace(_state.Message))
            {
                ShowStatus(InfoBarSeverity.Informational, Loc.T("cm_title"), _state.Message);
            }
            else
            {
                StatusInfoBar.IsOpen = false;
            }

            PresetCombo.ItemsSource = null;
            PresetCombo.ItemsSource = _state.Presets;
            _activePreset = _state.Presets.FirstOrDefault(p => p.Id == _state.ActivePresetId)
                ?? _state.Presets.FirstOrDefault();
            PresetCombo.SelectedItem = _activePreset;
            DeletePresetBtn.IsEnabled = _state.Presets.Count > 1;

            AdvProtocolText.Text = _state.IsV2
                ? "Protocol: Lenovo Capability Data V2 (LENOVO_CAPABILITY_DATA_01 / LENOVO_OTHER_METHOD)"
                : "Protocol: Lenovo Custom Mode V1 fallback";

            BuildCapabilityPanels();
            BuildFanControls();
        }
        finally
        {
            _suppressEvents = false;
        }
    }

    private void BuildCapabilityPanels()
    {
        CpuPanel.Children.Clear();
        GpuPanel.Children.Clear();
        if (_state is null || _activePreset is null) return;

        foreach (var cap in _state.Capabilities)
        {
            bool isGpu = cap.Id.StartsWith("GPU", StringComparison.OrdinalIgnoreCase);
            var targetPanel = isGpu ? GpuPanel : CpuPanel;
            targetPanel.Children.Add(CreateCapabilityCard(cap));
        }

        if (CpuPanel.Children.Count == 0)
        {
            CpuPanel.Children.Add(new TextBlock
            {
                Text = _state.Message ?? Loc.T("hw_not_supported"),
                Foreground = Application.Current.Resources["MutedTextBrush"] as Brush,
                TextWrapping = TextWrapping.Wrap
            });
        }
        if (GpuPanel.Children.Count == 0)
        {
            GpuPanel.Children.Add(new TextBlock
            {
                Text = _state.Message ?? Loc.T("hw_not_supported"),
                Foreground = Application.Current.Resources["MutedTextBrush"] as Brush,
                TextWrapping = TextWrapping.Wrap
            });
        }
    }

    private Border CreateCapabilityCard(StepperValueDto cap)
    {
        int currentVal = _activePreset is not null && _activePreset.Values.TryGetValue(cap.Id, out int v)
            ? v
            : cap.Value;

        var titleText = new TextBlock { Text = Loc.T($"cm_cap_{cap.Id}"), FontWeight = Microsoft.UI.Text.FontWeights.SemiBold, FontSize = 13.5 };
        if (titleText.Text == $"cm_cap_{cap.Id}") titleText.Text = cap.Id;

        var descText = new TextBlock
        {
            Text = Loc.T($"cm_cap_{cap.Id}_d"),
            FontSize = 11.5,
            Foreground = Application.Current.Resources["MutedTextBrush"] as Brush,
            TextWrapping = TextWrapping.Wrap
        };
        if (descText.Text == $"cm_cap_{cap.Id}_d") descText.Text = string.Empty;

        var leftStack = new StackPanel { Spacing = 3 };
        leftStack.Children.Add(titleText);
        if (!string.IsNullOrEmpty(descText.Text)) leftStack.Children.Add(descText);

        string warnKey = $"cm_cap_{cap.Id}_w";
        string warnTxt = Loc.T(warnKey);
        if (warnTxt != warnKey)
        {
            leftStack.Children.Add(new TextBlock
            {
                Text = $"⚠ {warnTxt}",
                FontSize = 11,
                Foreground = new SolidColorBrush(Color.FromArgb(255, 245, 158, 11)),
                TextWrapping = TextWrapping.Wrap
            });
        }

        var grid = new Grid { ColumnSpacing = 12 };
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = GridLength.Auto });

        Grid.SetColumn(leftStack, 0);
        grid.Children.Add(leftStack);

        var resetBtn = new Button { Padding = new Thickness(8, 6, 8, 6), Content = new FontIcon { Glyph = "\uE72C", FontSize = 12 } };
        Grid.SetColumn(resetBtn, 3);
        grid.Children.Add(resetBtn);

        if (cap.Steps.Count > 0)
        {
            var combo = new ComboBox { MinWidth = 105, VerticalAlignment = VerticalAlignment.Center };
            foreach (int s in cap.Steps) combo.Items.Add(s);
            combo.SelectedItem = cap.Steps.Contains(currentVal) ? currentVal : cap.Steps.First();
            combo.SelectionChanged += (_, _) =>
            {
                if (_suppressEvents || _activePreset is null || combo.SelectedItem is not int sel) return;
                _activePreset.Values[cap.Id] = sel;
            };
            resetBtn.Click += (_, _) =>
            {
                if (cap.DefaultValue is int dv && cap.Steps.Contains(dv)) combo.SelectedItem = dv;
            };
            Grid.SetColumn(combo, 1);
            grid.Children.Add(combo);
        }
        else
        {
            int min = Math.Min(cap.Min, currentVal);
            int max = Math.Max(cap.Max, currentVal);
            var valLabel = new TextBlock
            {
                Text = $"{currentVal} {cap.Unit}",
                MinWidth = 56,
                VerticalAlignment = VerticalAlignment.Center,
                FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                TextAlignment = TextAlignment.Right
            };
            var slider = new Slider
            {
                Minimum = min,
                Maximum = max,
                StepFrequency = Math.Max(1, cap.Step),
                Value = currentVal,
                Width = 170,
                VerticalAlignment = VerticalAlignment.Center
            };
            slider.ValueChanged += (_, args) =>
            {
                int rounded = (int)Math.Round(args.NewValue);
                valLabel.Text = $"{rounded} {cap.Unit}";
                if (!_suppressEvents && _activePreset is not null)
                    _activePreset.Values[cap.Id] = rounded;
            };
            resetBtn.Click += (_, _) =>
            {
                if (cap.DefaultValue is int dv) slider.Value = Math.Clamp(dv, min, max);
            };
            Grid.SetColumn(slider, 1);
            Grid.SetColumn(valLabel, 2);
            grid.Children.Add(slider);
            grid.Children.Add(valLabel);
        }

        return new Border
        {
            Style = Application.Current.Resources["FluentCardStyle"] as Style,
            Padding = new Thickness(16, 12, 16, 12),
            Child = grid
        };
    }

    private void BuildFanControls()
    {
        if (_state is null || _activePreset is null) return;
        FanSlidersGrid.ColumnDefinitions.Clear();
        FanSlidersGrid.Children.Clear();

        if (_activePreset.FanLevels.Count != 10)
        {
            _activePreset.FanLevels = _state.FanDefaultLevels.Count == 10
                ? new List<ushort>(_state.FanDefaultLevels)
                : new List<ushort> { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 };
        }

        bool fullSpeed = _activePreset.FanFullSpeed;
        FanFullSpeedToggle.IsOn = fullSpeed;

        for (int i = 0; i < 10; i++)
        {
            int idx = i;
            FanSlidersGrid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });

            int minLvl = _state.FanMinLevels.Count == 10 ? _state.FanMinLevels[idx] : 1;
            int temp = _state.FanTemps.Count == 10 ? _state.FanTemps[idx] : 40 + idx * 5;

            var cell = new Grid();
            cell.RowDefinitions.Add(new RowDefinition { Height = new GridLength(175) });
            cell.RowDefinitions.Add(new RowDefinition { Height = GridLength.Auto });

            var sl = new Slider
            {
                Orientation = Orientation.Vertical,
                Minimum = minLvl,
                Maximum = 10,
                StepFrequency = 1,
                Value = Math.Clamp(_activePreset.FanLevels[idx], minLvl, 10),
                HorizontalAlignment = HorizontalAlignment.Center,
                VerticalAlignment = VerticalAlignment.Stretch,
                IsEnabled = !fullSpeed,
                Opacity = 0.01 // Invisible hit area — rendered cleanly on FanCanvas
            };
            ToolTipService.SetToolTip(sl, $"{temp}°C → {_activePreset.FanLevels[idx] * 10}%");
            sl.ValueChanged += (_, args) =>
            {
                if (_activePreset is null) return;
                ushort lvl = (ushort)Math.Round(args.NewValue);
                _activePreset.FanLevels[idx] = lvl;
                ToolTipService.SetToolTip(sl, $"{temp}°C → {lvl * 10}%");
                DrawFanCurve();
            };
            _fanSliders[idx] = sl;

            var lbl = new TextBlock
            {
                Text = $"{temp}°C",
                FontSize = 10.5,
                HorizontalAlignment = HorizontalAlignment.Center,
                Foreground = Application.Current.Resources["MutedTextBrush"] as Brush,
                Margin = new Thickness(0, 6, 0, 0)
            };
            _fanLabels[idx] = lbl;

            Grid.SetRow(sl, 0);
            Grid.SetRow(lbl, 1);
            cell.Children.Add(sl);
            cell.Children.Add(lbl);
            Grid.SetColumn(cell, idx);
            FanSlidersGrid.Children.Add(cell);
        }

        DrawFanCurve();
    }

    private void FanCanvas_SizeChanged(object sender, SizeChangedEventArgs e) => DrawFanCurve();

    private void DrawFanCurve()
    {
        if (FanCanvas is null || _activePreset is null || _activePreset.FanLevels.Count != 10) return;
        double w = FanCanvas.ActualWidth;
        double h = FanCanvas.ActualHeight;
        if (w < 40 || h < 40) return;

        FanCanvas.Children.Clear();

        var gridBrush = new SolidColorBrush(Color.FromArgb(40, 255, 255, 255));
        var accentBrush = new SolidColorBrush(Color.FromArgb(255, 56, 189, 248));
        var strokeBrush = new SolidColorBrush(Color.FromArgb(140, 148, 163, 184));

        // Horizontal gridlines (20%, 40%, 60%, 80%, 100%)
        for (int g = 0; g <= 4; g++)
        {
            double gy = (h - 14) * (g / 4.0) + 7;
            var line = new Line { X1 = 0, X2 = w, Y1 = gy, Y2 = gy, Stroke = gridBrush, StrokeThickness = 1 };
            FanCanvas.Children.Add(line);
        }

        double colW = w / 10.0;
        var poly = new Polyline { Stroke = strokeBrush, StrokeThickness = 2 };

        for (int i = 0; i < 10; i++)
        {
            double x = colW * i + colW / 2.0;
            // Vertical track line
            FanCanvas.Children.Add(new Line { X1 = x, X2 = x, Y1 = 7, Y2 = h - 7, Stroke = gridBrush, StrokeThickness = 2 });

            double pct = Math.Clamp((int)_activePreset.FanLevels[i], 0, 10) / 10.0;
            double y = (h - 14) * (1.0 - pct) + 7;
            poly.Points.Add(new Point(x, y));
        }
        FanCanvas.Children.Add(poly);

        for (int i = 0; i < 10; i++)
        {
            double x = colW * i + colW / 2.0;
            double pct = Math.Clamp((int)_activePreset.FanLevels[i], 0, 10) / 10.0;
            double y = (h - 14) * (1.0 - pct) + 7;
            var dot = new Ellipse
            {
                Width = 14,
                Height = 14,
                Fill = _activePreset.FanFullSpeed ? new SolidColorBrush(Color.FromArgb(255, 245, 158, 11)) : accentBrush,
                Stroke = new SolidColorBrush(Colors.White),
                StrokeThickness = 1.5
            };
            Canvas.SetLeft(dot, x - 7);
            Canvas.SetTop(dot, y - 7);
            FanCanvas.Children.Add(dot);
        }
    }

    private void FanFullSpeedToggle_Toggled(object sender, RoutedEventArgs e)
    {
        if (_suppressEvents || _activePreset is null) return;
        _activePreset.FanFullSpeed = FanFullSpeedToggle.IsOn;
        for (int i = 0; i < 10; i++)
        {
            if (_fanSliders[i] is not null) _fanSliders[i].IsEnabled = !_activePreset.FanFullSpeed;
        }
        DrawFanCurve();
    }

    private void FanResetBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_state is null || _activePreset is null) return;
        _activePreset.FanLevels = _state.FanDefaultLevels.Count == 10
            ? new List<ushort>(_state.FanDefaultLevels)
            : new List<ushort> { 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 };
        _activePreset.FanFullSpeed = false;
        _suppressEvents = true;
        BuildFanControls();
        _suppressEvents = false;
    }

    private void PresetCombo_SelectionChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressEvents || _state is null || PresetCombo.SelectedItem is not LenovoCustomPresetDto preset) return;
        _activePreset = preset;
        _state.ActivePresetId = preset.Id;
        _suppressEvents = true;
        BuildCapabilityPanels();
        BuildFanControls();
        _suppressEvents = false;
    }

    private async void AddPresetBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_state is null || _activePreset is null) return;
        var box = new TextBox { Text = $"Preset {_state.Presets.Count + 1}" };
        var dlg = new ContentDialog
        {
            XamlRoot = RootGrid.XamlRoot,
            Title = Loc.T("cm_add_preset"),
            Content = box,
            PrimaryButtonText = Loc.T("cm_add_preset"),
            CloseButtonText = Loc.T("bw_confirm_cancel")
        };
        if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;

        string name = string.IsNullOrWhiteSpace(box.Text) ? $"Preset {_state.Presets.Count + 1}" : box.Text.Trim();
        var clone = new LenovoCustomPresetDto
        {
            Id = Guid.NewGuid().ToString(),
            Name = name,
            Values = new Dictionary<string, int>(_activePreset.Values),
            FanLevels = new List<ushort>(_activePreset.FanLevels),
            FanFullSpeed = _activePreset.FanFullSpeed
        };
        _state.Presets.Add(clone);
        _state.ActivePresetId = clone.Id;
        BindAll();
    }

    private async void RenamePresetBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_activePreset is null) return;
        var box = new TextBox { Text = _activePreset.Name };
        var dlg = new ContentDialog
        {
            XamlRoot = RootGrid.XamlRoot,
            Title = Loc.T("cm_rename_preset"),
            Content = box,
            PrimaryButtonText = Loc.T("cm_save"),
            CloseButtonText = Loc.T("bw_confirm_cancel")
        };
        if (await dlg.ShowAsync() != ContentDialogResult.Primary) return;
        if (!string.IsNullOrWhiteSpace(box.Text))
        {
            _activePreset.Name = box.Text.Trim();
            BindAll();
        }
    }

    private async void DeletePresetBtn_Click(object sender, RoutedEventArgs e)
    {
        if (_state is null || _activePreset is null || _state.Presets.Count <= 1) return;
        try
        {
            _state = await WinTuneCoreBridge.Instance.LenovoDeleteCustomPresetAsync(_activePreset.Id);
            BindAll();
        }
        catch (Exception ex)
        {
            ShowStatus(InfoBarSeverity.Error, Loc.T("cm_delete_preset"), ex.Message);
        }
    }

    private void LoadDefaults_Click(object sender, RoutedEventArgs e)
    {
        if (_state is null || _activePreset is null || sender is not MenuFlyoutItem item || item.Tag is not string tag) return;
        if (tag == "Default")
        {
            foreach (var cap in _state.Capabilities)
            {
                if (cap.DefaultValue is int dv) _activePreset.Values[cap.Id] = dv;
            }
            _activePreset.FanLevels = new List<ushort>(_state.FanDefaultLevels);
            _activePreset.FanFullSpeed = false;
        }
        else
        {
            var found = _state.ModeDefaults.FirstOrDefault(m => string.Equals(m.Mode, tag, StringComparison.OrdinalIgnoreCase));
            if (found is not null)
            {
                foreach (var kv in found.Values) _activePreset.Values[kv.Key] = kv.Value;
            }
        }
        _suppressEvents = true;
        BuildCapabilityPanels();
        BuildFanControls();
        _suppressEvents = false;
    }

    private async Task SaveAsync(bool applyAndClose)
    {
        if (_state is null || _activePreset is null) return;
        SaveBtn.IsEnabled = false;
        SaveCloseBtn.IsEnabled = false;
        try
        {
            var payload = new LenovoCustomModeSavePayload
            {
                ActivePresetId = _activePreset.Id,
                Presets = _state.Presets
            };
            _state = await WinTuneCoreBridge.Instance.SaveApplyLenovoCustomModeAsync(payload, applyAndClose);
            if (applyAndClose)
            {
                UiHelpers.Notify(InfoBarSeverity.Success, Loc.T("cm_title"), Loc.T("cm_apply_ok"));
                Close();
            }
            else
            {
                ShowStatus(InfoBarSeverity.Success, Loc.T("cm_title"), Loc.T("cm_save_ok"));
            }
        }
        catch (Exception ex)
        {
            ShowStatus(InfoBarSeverity.Error, Loc.T("cm_title"), ex.Message);
        }
        finally
        {
            SaveBtn.IsEnabled = true;
            SaveCloseBtn.IsEnabled = true;
        }
    }

    private void SaveBtn_Click(object sender, RoutedEventArgs e) => _ = SaveAsync(applyAndClose: false);
    private void SaveCloseBtn_Click(object sender, RoutedEventArgs e) => _ = SaveAsync(applyAndClose: true);

    private void ShowStatus(InfoBarSeverity severity, string title, string message)
    {
        StatusInfoBar.Severity = severity;
        StatusInfoBar.Title = title;
        StatusInfoBar.Message = message;
        StatusInfoBar.IsOpen = true;
    }
}
