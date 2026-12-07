using System.Diagnostics;
using System.Runtime.InteropServices;

namespace QuietSwitch;

internal enum PanelShortcut { Off, CtrlAltQ, CtrlShiftQ }

internal sealed class Tray : ApplicationContext
{
    internal TrayMenu Menu { get; } = new();
    private readonly ToolStripMenuItem message;
    private readonly ToolStripMenuItem appearance;
    private readonly ToolStripMenuItem privacyMode;
    private readonly ToolStripMenuItem undoPrivacy;
    private readonly ToolStripMenuItem temporary;
    private readonly ToolStripMenuItem panel;
    private readonly ToolStripMenuItem languageMenu;
    private readonly ToolStripMenuItem shortcutMenu;
    private readonly ToolStripMenuItem settingsMenu;
    private readonly ToolStripMenuItem pin;
    private readonly ToolStripMenuItem about;
    private readonly ToolStripMenuItem exit;
    private readonly System.Windows.Forms.Timer refreshTimer = new() { Interval = 1800 };
    private readonly System.Windows.Forms.Timer hoverTimer = new() { Interval = 50 };
    private readonly Icon icon;
    private readonly ShellTrayIcon trayIcon;
    private readonly Row[] rows;
    private readonly HashSet<Row> undo = [];
    private readonly Dictionary<Row, TimedAccess> timed = [];
    private readonly Func<Point> pointer;
    private readonly string executablePath;
    private UiStrings strings = new(UiStrings.ReadPreference("Language", UiLanguage.English));
    private TrayTheme theme = UiStrings.ReadPreference("Theme", TrayTheme.System);
    private PanelShortcut shortcut = UiStrings.ReadPreference("Shortcut", PanelShortcut.Off);
    private Rectangle hoverBounds;
    private long hoverStarted;
    private long? leftPopupAt;
    private bool pinned;
    private bool busy;
    private bool dialogOpen;
    private TrayDialog? aboutDialog;
    private Task? pendingRefresh;
    private Row? settingsTarget;

    private sealed class Row(string label, SwitchMenuItem item, Func<Task<DeviceState>> read, Func<bool, Task> set,
        string settings)
    {
        internal string Label { get; } = label;
        internal SwitchMenuItem Item { get; } = item;
        internal Func<Task<DeviceState>> Read { get; } = read;
        internal Func<bool, Task> Set { get; } = set;
        internal string Settings { get; } = settings;
        internal DeviceState State { get; set; }
        internal bool Changing { get; set; }
    }

    private sealed record TimedAccess(DateTimeOffset Until, System.Windows.Forms.Timer Timer);

    public Tray(Func<Point>? pointer = null, string? executablePath = null)
    {
        this.pointer = pointer ?? (() => Cursor.Position);
        this.executablePath = executablePath ?? Environment.ProcessPath!;
        using var iconStream = typeof(Tray).Assembly.GetManifestResourceStream("QuietSwitch.QuietSwitch.ico")!;
        using var sourceIcon = new Icon(iconStream);
        icon = (Icon)sourceIcon.Clone();

        var startup = new StartupRegistration(this.executablePath);
        rows =
        [
            MakeRow("Wi-Fi", Wifi.ReadAsync, Wifi.SetAsync, "ms-settings:network-wifi", DeviceIcons.Wifi()),
            MakeRow("Camera access", () => Task.Run(() => PrivacyAccess.Read(PrivacyTarget.Camera)),
                enabled => PrivacyAccess.SetAsync(PrivacyTarget.Camera, enabled), "ms-settings:privacy-webcam", DeviceIcons.Camera()),
            MakeRow("Microphone access", () => Task.Run(() => PrivacyAccess.Read(PrivacyTarget.Microphone)),
                enabled => PrivacyAccess.SetAsync(PrivacyTarget.Microphone, enabled), "ms-settings:privacy-microphone", DeviceIcons.Microphone()),
            MakeRow("Start with Windows", () => Task.FromResult(startup.Read()), enabled =>
            {
                startup.Set(enabled);
                return Task.CompletedTask;
            }, "ms-settings:startupapps")
        ];

        foreach (var row in rows.Take(3))
            Menu.Items.Add(row.Item);
        Menu.Items.Add(new TrayDivider(Menu));
        privacyMode = ActionItem(async () => await ApplyPrivacyAsync(false));
        undoPrivacy = ActionItem(async () => await ApplyPrivacyAsync(true));
        undoPrivacy.Visible = false;
        temporary = new TrayActionItem("", Menu);
        foreach (var row in rows.Take(3))
        {
            var item = new ToolStripMenuItem { Tag = row };
            item.Click += async (_, _) => await ConfigureTemporaryAsync(row);
            temporary.DropDownItems.Add(item);
        }
        message = ActionItem(() => { if (settingsTarget is Row row) OpenSettings(row); return Task.CompletedTask; });
        message.Visible = false;
        Menu.Items.AddRange([privacyMode, undoPrivacy, temporary, message, new TrayDivider(Menu), rows[3].Item, new TrayDivider(Menu)]);

        appearance = new TrayActionItem("", Menu);
        foreach (var choice in Enum.GetValues<TrayTheme>())
        {
            var item = new ToolStripMenuItem { Tag = choice };
            item.Click += (_, _) => ChangeTheme(choice);
            appearance.DropDownItems.Add(item);
        }

        panel = new TrayActionItem("", Menu);
        languageMenu = new ToolStripMenuItem();
        foreach (var (choice, title) in new[] {(UiLanguage.English, "English"), (UiLanguage.French, "Français"), (UiLanguage.Arabic, "العربية")})
        {
            var item = new ToolStripMenuItem(title) { Tag = choice };
            item.Click += (_, _) => ChangeLanguage(choice);
            languageMenu.DropDownItems.Add(item);
        }

        shortcutMenu = new ToolStripMenuItem();
        foreach (var (choice, title) in new[] {(PanelShortcut.Off, "Off"), (PanelShortcut.CtrlAltQ, "Ctrl + Alt + Q"),
                     (PanelShortcut.CtrlShiftQ, "Ctrl + Shift + Q")})
        {
            var item = new ToolStripMenuItem(title) { Tag = choice };
            item.Click += (_, _) => ChangeShortcut(choice);
            shortcutMenu.DropDownItems.Add(item);
        }

        pin = new ToolStripMenuItem();
        pin.Click += (_, _) => { pinned = !pinned; leftPopupAt = null; UpdateActions(); };
        settingsMenu = new ToolStripMenuItem();
        foreach (var row in rows.Take(3))
        {
            var item = new ToolStripMenuItem { Tag = row };
            item.Click += (_, _) => OpenSettings(row);
            settingsMenu.DropDownItems.Add(item);
        }
        panel.DropDownItems.AddRange([languageMenu, shortcutMenu, pin, settingsMenu]);

        trayIcon = new ShellTrayIcon(icon);
        if (!trayIcon.TrySetShortcut(shortcut))
            shortcut = PanelShortcut.Off;

        about = ActionItem(() =>
        {
            ShowAbout();
            return Task.CompletedTask;
        });
        exit = ActionItem(ExitAsync);
        Menu.Items.AddRange([appearance, panel, about, exit]);

        Menu.Opening += (_, _) => ApplyTheme();
        Menu.Opened += async (_, _) =>
        {
            refreshTimer.Start();
            await RefreshAsync();
        };
        Menu.Closing += (_, e) =>
        {
            if (e.CloseReason == ToolStripDropDownCloseReason.ItemClicked ||
                (pinned && e.CloseReason is ToolStripDropDownCloseReason.AppClicked or ToolStripDropDownCloseReason.AppFocusChange))
                e.Cancel = true;
        };
        Menu.Closed += (_, _) =>
        {
            pinned = false;
            refreshTimer.Stop();
            hoverTimer.Stop();
            UpdateActions();
        };
        hoverTimer.Tick += (_, _) => UpdateHover();
        refreshTimer.Tick += async (_, _) => await RefreshAsync();
        trayIcon.Hover += () =>
        {
            if (!dialogOpen && aboutDialog is null && !hoverTimer.Enabled && !Menu.Visible)
                BeginHover(trayIcon.Bounds);
        };
        trayIcon.Activate += ShowNow;
        ApplyLanguage();
    }

    internal bool IsPolling => refreshTimer.Enabled || hoverTimer.Enabled;

    internal void ShowNow()
    {
        if (dialogOpen)
            return;
        aboutDialog?.Close();
        SetForegroundWindow(trayIcon.Handle);
        if (!Menu.Visible)
            OpenMenu(trayIcon.Bounds);
        Menu.Focus();
        rows[0].Item.Select();
    }

    private ToolStripMenuItem ActionItem(Func<Task> action) =>
        new TrayActionItem("", Menu, async (_, _) => await action());

    private Row MakeRow(string label, Func<Task<DeviceState>> read, Func<bool, Task> set, string settings, Image? image = null)
    {
        var item = new SwitchMenuItem(label, image, Menu)
        {
            Enabled = false,
            ShortcutKeyDisplayString = "…"
        };
        var row = new Row(label, item, read, set, settings);
        item.Click += async (_, _) => await RunAsync(async () =>
        {
            DeviceState current = await row.Read();
            if (current.ToggleTarget() is not bool enabled)
                return;
            if (await ChangeAsync(row, enabled))
            {
                undo.Remove(row);
                CancelTimer(row);
            }
        });
        return row;
    }

    private void ApplyLanguage()
    {
        Menu.RightToLeft = strings.IsRightToLeft ? RightToLeft.Yes : RightToLeft.No;
        Menu.ContentWidthDip = strings.Language == UiLanguage.French ? 285 : 255;
        privacyMode.Text = strings.Text("Privacy mode");
        undoPrivacy.Text = strings.Text("Undo privacy mode");
        temporary.Text = strings.Text("Temporary access");
        appearance.Text = strings.Language == UiLanguage.English ? "&Appearance" : strings.Text("Appearance");
        panel.Text = strings.Text("Panel options");
        languageMenu.Text = strings.Text("Language");
        shortcutMenu.Text = strings.Text("Keyboard shortcut");
        settingsMenu.Text = strings.Text("Open Windows Settings");
        about.Text = strings.Language == UiLanguage.English ? "A&bout" : strings.Text("About");
        exit.Text = strings.Text("Exit Quiet Switch");
        foreach (ToolStripMenuItem item in appearance.DropDownItems)
            item.Text = strings.Text(item.Tag!.ToString()!);
        foreach (ToolStripMenuItem item in settingsMenu.DropDownItems)
            item.Text = strings.Text(((Row)item.Tag!).Label);
        shortcutMenu.DropDownItems[0].Text = strings.Text("Off");
        ApplyTheme();
        UpdateRows();
    }

    private void ApplyTheme()
    {
        Menu.ApplyTheme(theme);
        StyleSubmenu(appearance);
        StyleSubmenu(panel);
        StyleSubmenu(temporary);
        foreach (ToolStripMenuItem item in appearance.DropDownItems)
            item.Checked = Equals(item.Tag, theme);
    }

    private void StyleSubmenu(ToolStripMenuItem parent)
    {
        var dropdown = parent.DropDown;
        dropdown.Renderer = Menu.Renderer;
        dropdown.BackColor = Menu.Palette.Surface;
        dropdown.RightToLeft = Menu.RightToLeft;
        dropdown.SizeChanged -= RoundSubmenu;
        dropdown.SizeChanged += RoundSubmenu;
        RoundSubmenu(dropdown, EventArgs.Empty);
        foreach (ToolStripMenuItem child in parent.DropDownItems.OfType<ToolStripMenuItem>())
            if (child.HasDropDownItems)
                StyleSubmenu(child);
    }

    private static void RoundSubmenu(object? sender, EventArgs e)
    {
        if (sender is ToolStripDropDown dropdown)
            TrayMenu.ApplyCorners(dropdown, 13);
    }

    private void ChangeLanguage(UiLanguage choice)
    {
        try { UiStrings.SavePreference("Language", choice); }
        catch (Exception error) when (error is UnauthorizedAccessException or IOException or System.Security.SecurityException)
        { Inform(strings.Text("Unable to save the preference.")); return; }
        strings = new(choice);
        message.Visible = false;
        ApplyLanguage();
    }

    private void ChangeTheme(TrayTheme choice)
    {
        try { TrayAppearance.Write(choice); }
        catch (Exception error) when (error is UnauthorizedAccessException or IOException or System.Security.SecurityException)
        { Inform(strings.Text("Unable to save the preference.")); return; }
        theme = choice;
        ApplyTheme();
    }

    private void ChangeShortcut(PanelShortcut choice)
    {
        if (!trayIcon.TrySetShortcut(choice))
        {
            Fail(null, strings.Text("Keyboard shortcut is already in use."));
            return;
        }
        try { UiStrings.SavePreference("Shortcut", choice); }
        catch (Exception error) when (error is UnauthorizedAccessException or IOException or System.Security.SecurityException)
        {
            trayIcon.TrySetShortcut(shortcut);
            Inform(strings.Text("Unable to save the preference."));
            return;
        }
        shortcut = choice;
        UpdateActions();
    }

    internal void BeginHover(Rectangle bounds)
    {
        if (bounds.IsEmpty)
            return;
        hoverBounds = bounds;
        hoverStarted = Environment.TickCount64;
        leftPopupAt = null;
        hoverTimer.Start();
    }

    private void UpdateHover()
    {
        Point position = pointer();
        bool overIcon = hoverBounds.Contains(position);
        long now = Environment.TickCount64;
        if (!Menu.Visible)
        {
            if (!overIcon)
                hoverTimer.Stop();
            else if (now - hoverStarted >= 350)
                OpenMenu(hoverBounds);
            return;
        }

        if (pinned || overIcon || Menu.Bounds.Contains(position) || IsOverSubmenu(Menu, position))
        {
            leftPopupAt = null;
            return;
        }
        leftPopupAt ??= now;
        if (now - leftPopupAt >= 450)
            Menu.Close();
    }

    private static bool IsOverSubmenu(ToolStrip parent, Point position) =>
        parent.Items.OfType<ToolStripMenuItem>().Any(item => item.HasDropDownItems && item.DropDown.Visible &&
            (item.DropDown.Bounds.Contains(position) || IsOverSubmenu(item.DropDown, position)));

    private void OpenMenu(Rectangle bounds)
    {
        if (bounds.IsEmpty)
        {
            var area = Screen.FromPoint(pointer()).WorkingArea;
            Menu.Show(new Point(area.Right - 8, area.Bottom - 4), ToolStripDropDownDirection.AboveLeft);
            return;
        }
        var workArea = Screen.FromRectangle(bounds).WorkingArea;
        if (bounds.Bottom <= workArea.Top)
            Menu.Show(new Point(bounds.Right, bounds.Bottom), ToolStripDropDownDirection.BelowLeft);
        else if (bounds.Right <= workArea.Left)
            Menu.Show(new Point(bounds.Right, bounds.Top), ToolStripDropDownDirection.Right);
        else if (bounds.Left >= workArea.Right)
            Menu.Show(new Point(bounds.Left, bounds.Top), ToolStripDropDownDirection.Left);
        else
            Menu.Show(new Point(bounds.Right, bounds.Top), ToolStripDropDownDirection.AboveLeft);
    }

    private Task RefreshAsync()
    {
        if (busy)
            return Task.CompletedTask;
        if (pendingRefresh is { IsCompleted: false })
            return pendingRefresh;
        return pendingRefresh = ReadRowsAsync();
    }

    private async Task ReadRowsAsync()
    {
        await Task.WhenAll(rows.Select(async row =>
        {
            try { row.State = await row.Read(); }
            catch { row.State = DeviceState.Unavailable; }
        }));
        UpdateRows();
    }

    private void UpdateRows()
    {
        foreach (var row in rows)
        {
            row.Item.SetState(row.State, strings.Text(row.Label), strings.Text(row.Changing ? "Changing…" : row.State.ToString()), row.Changing);
            row.Item.Enabled = !busy && row.State.ToggleTarget().HasValue;
        }
        UpdateActions();
    }

    private void UpdateActions()
    {
        privacyMode.Enabled = !busy;
        undoPrivacy.Visible = undo.Count > 0;
        undoPrivacy.Enabled = !busy;
        temporary.Enabled = !busy;
        foreach (ToolStripMenuItem item in temporary.DropDownItems)
        {
            var row = (Row)item.Tag!;
            var label = strings.Text(row.Label);
            if (timed.TryGetValue(row, out var access))
            {
                string until = access.Until.ToLocalTime().ToString("t", strings.Culture);
                item.Text = string.Format(strings.Culture, strings.Text("{0} until {1}"), label, until);
                item.Enabled = !busy;
            }
            else
            {
                item.Text = label;
                item.Enabled = !busy && row.State is DeviceState.On or DeviceState.Off;
            }
        }
        pin.Text = strings.Text(pinned ? "Unpin panel" : "Pin panel open");
        pin.Checked = pinned;
        exit.Enabled = !busy;
        foreach (ToolStripMenuItem item in languageMenu.DropDownItems)
            item.Checked = Equals(item.Tag, strings.Language);
        foreach (ToolStripMenuItem item in shortcutMenu.DropDownItems)
            item.Checked = Equals(item.Tag, shortcut);
    }

    private async Task RunAsync(Func<Task> action)
    {
        if (pendingRefresh is not null)
            await pendingRefresh;
        if (busy)
            return;
        busy = true;
        message.Visible = false;
        UpdateRows();
        try { await action(); }
        catch (Exception error) { Fail(null, strings.Text(error.Message)); }
        finally
        {
            busy = false;
            await RefreshAsync();
        }
    }

    private async Task<bool> ChangeAsync(Row row, bool enabled)
    {
        row.Changing = true;
        UpdateRows();
        try
        {
            await row.Set(enabled);
            await DeviceStates.VerifyAsync(row.Read, enabled);
            row.State = enabled ? DeviceState.On : DeviceState.Off;
            return true;
        }
        catch (Exception error)
        {
            Fail(row, strings.Text(error.Message));
            return false;
        }
        finally
        {
            row.Changing = false;
            UpdateRows();
        }
    }

    private Task ApplyPrivacyAsync(bool restore) => RunAsync(async () =>
    {
        bool complete = true;
        var targets = restore ? undo.ToArray() : rows.Skip(1).Take(2).ToArray();
        foreach (var row in targets)
        {
            var current = await row.Read();
            var desired = restore ? DeviceState.On : DeviceState.Off;
            if (current == desired)
            {
                if (restore)
                    undo.Remove(row);
                else
                    CancelTimer(row);
                continue;
            }
            if (current == DeviceState.Unavailable)
            {
                Fail(row, strings.Text("Unavailable"));
                complete = false;
                continue;
            }
            if (!await ChangeAsync(row, restore))
            {
                complete = false;
                continue;
            }
            if (restore)
                undo.Remove(row);
            else if (!timed.ContainsKey(row))
                undo.Add(row);
            CancelTimer(row);
        }
        if (complete)
            Inform(strings.Text(restore ? "Privacy mode undone" : "Privacy mode applied"));
    });

    private void ShowAbout()
    {
        Menu.Close();
        if (aboutDialog is not null)
        {
            aboutDialog.Activate();
            return;
        }

        var dialog = AboutDialog.Create(Menu.Palette, icon, strings);
        aboutDialog = dialog;
        dialog.FormClosed += (_, _) => aboutDialog = null;
        try { dialog.Show(trayIcon); }
        catch
        {
            aboutDialog = null;
            dialog.Dispose();
            throw;
        }
    }

    private void ShowDialog(Action show)
    {
        if (dialogOpen)
            return;
        dialogOpen = true;
        Menu.Close();
        try { show(); }
        finally { dialogOpen = false; }
    }

    private async Task ConfigureTemporaryAsync(Row row)
    {
        if (dialogOpen || busy)
            return;
        bool active = timed.TryGetValue(row, out var previous);
        int initial = active ? (int)Math.Ceiling((previous!.Until - DateTimeOffset.UtcNow).TotalMinutes) : 10;
        int? minutes = null;
        ShowDialog(() => minutes = DurationDialog.Choose(trayIcon, Menu.Palette, icon, strings,
            strings.Text(row.Label), initial, active));
        if (minutes is not int duration)
            return;

        await RunAsync(async () =>
        {
            if (duration == 0)
            {
                if (timed.ContainsKey(row))
                    await EndTemporaryAsync(row);
                return;
            }
            var device = await row.Read();
            if (device == DeviceState.Off)
            {
                if (!await ChangeAsync(row, true))
                    return;
            }
            else if (device != DeviceState.On)
            {
                Fail(row, strings.Text("Unavailable"));
                return;
            }
            undo.Remove(row);
            StartTimer(row, TimeSpan.FromMinutes(duration));
        });
    }

    private void StartTimer(Row row, TimeSpan duration)
    {
        CancelTimer(row);
        var timer = new System.Windows.Forms.Timer { Interval = (int)duration.TotalMilliseconds };
        var until = DateTimeOffset.UtcNow + duration;
        timed.Add(row, new(until, timer));
        timer.Tick += async (_, _) =>
        {
            timer.Stop();
            if (busy || pendingRefresh is { IsCompleted: false })
            {
                timer.Interval = 1000;
                timer.Start();
                return;
            }
            await RunAsync(() => EndTemporaryAsync(row));
        };
        timer.Start();
        Inform(strings.Format("Temporary access scheduled until {0}.", until.ToLocalTime().ToString("t", strings.Culture)));
    }

    private async Task EndTemporaryAsync(Row row)
    {
        if (await row.Read() == DeviceState.Off || await ChangeAsync(row, false))
            CancelTimer(row);
    }

    private void CancelTimer(Row row)
    {
        if (timed.Remove(row, out var value))
            value.Timer.Dispose();
    }

    private Task ExitAsync() => RunAsync(async () =>
    {
        foreach (var row in timed.Keys.ToArray())
            await EndTemporaryAsync(row);
        if (timed.Count == 0)
            ExitThread();
    });

    private void Inform(string text)
    {
        settingsTarget = null;
        message.Enabled = false;
        message.Text = text;
        message.ToolTipText = "";
        message.Visible = true;
    }

    private void Fail(Row? row, string error)
    {
        Inform(row is null ? error : strings.Format("Could not change {0}", strings.Text(row.Label)));
        settingsTarget = row;
        message.Enabled = row is not null;
        message.ToolTipText = error;
        trayIcon.ShowWarning(message.Text!, error);
    }

    private void OpenSettings(Row row)
    {
        try { Process.Start(new ProcessStartInfo(row.Settings) { UseShellExecute = true })?.Dispose(); }
        catch (Exception error) when (error is System.ComponentModel.Win32Exception or InvalidOperationException)
        { Fail(row, strings.Text("Windows could not open this settings page.")); }
    }

    protected override void Dispose(bool disposing)
    {
        if (disposing)
        {
            aboutDialog?.Dispose();
            aboutDialog = null;
            foreach (var value in timed.Values)
                value.Timer.Dispose();
            refreshTimer.Dispose();
            hoverTimer.Dispose();
            trayIcon.Dispose();
            foreach (var row in rows)
                row.Item.Image?.Dispose();
            Menu.Dispose();
            icon.Dispose();
        }
        base.Dispose(disposing);
    }

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool SetForegroundWindow(nint window);
}
