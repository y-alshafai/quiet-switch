using Microsoft.Win32;
using QuietSwitch;
using Windows.Devices.Radios;

namespace WindowsSmoke;

internal static class Smoke
{
    [STAThread]
    private static int Main(string[] args)
    {
        using Font? testFont = float.TryParse(Environment.GetEnvironmentVariable("QUIET_SWITCH_TEST_FONT_POINTS"),
            System.Globalization.CultureInfo.InvariantCulture, out float points) && points > 0
            ? new Font("Segoe UI", points) : null;
        if (testFont is not null)
            Application.SetDefaultFont(testFont);
        Application.EnableVisualStyles();
        Application.SetColorMode(SystemColorMode.System);
        int exitCode = 1;
        using var dispatcher = new Control();
        _ = dispatcher.Handle;
        dispatcher.BeginInvoke(async () =>
        {
            try
            {
                switch (args)
                {
                    case []:
                        Console.WriteLine($"Wi-Fi: {await Wifi.ReadAsync()}");
                        Console.WriteLine($"Wi-Fi access: {await Radio.RequestAccessAsync()}");
                        Console.WriteLine($"Camera access: {PrivacyAccess.Read(PrivacyTarget.Camera)}");
                        Console.WriteLine($"Microphone access: {PrivacyAccess.Read(PrivacyTarget.Microphone)}");
                        break;
                    case ["--camera" or "--microphone"]:
                        var target = args[0] == "--camera" ? PrivacyTarget.Camera : PrivacyTarget.Microphone;
                        await RoundTrip($"{target} access", () => Task.FromResult(PrivacyAccess.Read(target)),
                            enabled => PrivacyAccess.SetAsync(target, enabled));
                        break;
                    case ["--wifi"]:
                        await RoundTrip("Wi-Fi", Wifi.ReadAsync, Wifi.SetAsync);
                        break;
                    case ["--popup", string destination]:
                        await CheckPopup(destination, TrayTheme.Light);
                        break;
                    case ["--popup", string destination, "--dark"]:
                        await CheckPopup(destination, TrayTheme.Dark);
                        break;
                    case ["--startup", string executable]:
                        await CheckStartup(Path.GetFullPath(executable));
                        break;
                    case ["--appearance"]:
                        await CheckAppearance();
                        break;
                    case ["--languages"]:
                        CheckLanguages();
                        break;
                    case ["--demo"] or ["--demo", _]:
                        CheckDemo(args.Length == 2 ? args[1] : null);
                        break;
                    case ["--about-focus"]:
                        await CheckAboutFocus();
                        break;
                    default:
                        throw new InvalidOperationException("Use no arguments, --wifi, --camera, --microphone, --popup <png> [--dark], --startup <exe>, or --appearance.");
                }
                exitCode = 0;
            }
            catch (Exception error)
            {
                Console.Error.WriteLine(error);
            }
            finally
            {
                Application.ExitThread();
            }
        });
        Application.Run();
        return exitCode;
    }

    private static void CheckLanguages()
    {
        using var menu = new TrayMenu();
        using var image = DeviceIcons.Camera();
        var switchItem = new SwitchMenuItem("Camera access", image, menu);
        menu.Items.Add(switchItem);
        foreach (var language in Enum.GetValues<UiLanguage>())
        {
            var text = new UiStrings(language);
            menu.RightToLeft = text.IsRightToLeft ? RightToLeft.Yes : RightToLeft.No;
            switchItem.SetState(DeviceState.On, text.Text("Camera access"), text.Text("Changing…"), true);
            if (switchItem.AccessibleName != $"{text.Text("Camera access")}, {text.Text("Changing…")}")
                throw new InvalidOperationException("The switch state is not exposed in the selected language.");
            if (language != UiLanguage.English && (text.Text("Camera access") == "Camera access" ||
                text.Text("Privacy mode") == "Privacy mode"))
                throw new InvalidOperationException("A language falls back to English for a primary menu label.");
            if (menu.IsRtl != (language == UiLanguage.Arabic) ||
                menu.Mirror(10, 16, 255) != (menu.IsRtl ? 229 : 10))
                throw new InvalidOperationException("Tray layout direction is incorrect.");
            Console.WriteLine($"PASS {language}: localized labels, accessible pending state, and layout direction.");
        }
        int style = GetWindowLongW(menu.Handle, -20);
        if ((style & 0x80) == 0 || (style & 0x40000) != 0)
            throw new InvalidOperationException("The popup is not configured as a taskbar-free tool window.");
        Console.WriteLine("PASS: popup window styles exclude the taskbar button.");
    }

    [System.Runtime.InteropServices.DllImport("user32.dll", ExactSpelling = true)]
    private static extern int GetWindowLongW(nint window, int index);

    [System.Runtime.InteropServices.DllImport("user32.dll", ExactSpelling = true)]
    private static extern nint SendMessageW(nint window, int message, nint wParam, nint lParam);

    private static void CheckDemo(string? screenshots)
    {
        var palette = TrayPalette.For(TrayTheme.Dark);
        foreach (var language in Enum.GetValues<UiLanguage>())
        {
            var strings = new UiStrings(language);
            using var duration = DurationDialog.Create(palette, SystemIcons.Application, strings,
                strings.Text("Camera access"), 10, true, out var input);
            duration.Show();
            CheckSpacing(duration);
            var buttons = Descendants(duration).OfType<Button>().ToArray();
            foreach (int minutes in new[] { 5, 10, 20, 30 })
            {
                buttons.Single(button => button.Text == minutes.ToString(strings.Culture)).PerformClick();
                if (input.Text != minutes.ToString(strings.Culture))
                    throw new InvalidOperationException($"Preset {minutes} did not update the duration.");
            }
            input.Text = "17";
            buttons.Single(button => button.Text == "+").PerformClick();
            if (input.Text != "18")
                throw new InvalidOperationException("The increase button did not update a custom duration.");
            buttons.Single(button => button.Text == "−").PerformClick();
            if (input.Text != "17" || !buttons.Any(button => button.DialogResult == DialogResult.Yes))
                throw new InvalidOperationException("The decrease button or End now action is missing.");
            input.Text = "1441";
            duration.AcceptButton!.PerformClick();
            if (duration.DialogResult != DialogResult.None)
                throw new InvalidOperationException("The timer accepted a duration above the limit.");
            CheckSpacing(duration);
            input.Text = "20";
            if (!Descendants(duration).OfType<Label>().Any(label => label.Text.StartsWith(strings.Text("Ends around {0}").Split('{')[0])))
                throw new InvalidOperationException("The timer does not show the estimated end time.");
            Capture(duration, "timer", language);
            duration.AcceptButton.PerformClick();
            if (duration.DialogResult != DialogResult.OK)
                throw new InvalidOperationException("A valid duration was not accepted.");
            CheckToolWindow(duration);
            CheckRounded(duration);
            duration.Hide();
            using var start = DurationDialog.Create(palette, SystemIcons.Application, strings,
                strings.Text("Wi-Fi"), 15, false, out var startInput);
            start.Show();
            CheckSpacing(start);
            if (startInput.Text != "15" || start.AcceptButton is not Button startButton ||
                startButton.Text != strings.Text("Start timer"))
                throw new InvalidOperationException("The initial Wi-Fi timer is missing its start action.");
            Capture(start, "start", language);
            start.Hide();

            using var about = AboutDialog.Create(palette, SystemIcons.Application, strings);
            about.Show();
            CheckSpacing(about);
            CheckToolWindow(about);
            CheckRounded(about);
            var all = Descendants(about).ToArray();
            Capture(about, "about", language);
            if (!all.OfType<TrayParagraph>().Any(paragraph => paragraph.Text.Contains(strings.Text("Version 0.1.1"), StringComparison.Ordinal)))
                throw new InvalidOperationException("About does not show the release version.");
            var profile = all.OfType<LinkLabel>().Single();
            if (profile.Text != strings.Text("Built by Yamen Alshafai") ||
                profile.Links[0].LinkData as string != "https://github.com/y-alshafai" ||
                !AboutDialog.ReadText().Contains("https://github.com/y-alshafai", StringComparison.Ordinal))
                throw new InvalidOperationException("About is missing the author credit or GitHub link.");
            foreach (var paragraph in all.OfType<TrayParagraph>())
            {
                if (paragraph.Rtf?.Contains(@"\qj", StringComparison.Ordinal) != true ||
                    paragraph.MeasureHeight(paragraph.Width) > paragraph.Height)
                    throw new InvalidOperationException($"{language} About paragraph does not fit or lost justification: {paragraph.Text}");
                if (paragraph.CanSelect || paragraph.TabStop || paragraph.ShortcutsEnabled || !paragraph.ReadOnly ||
                    paragraph.AccessibleRole != AccessibleRole.StaticText || SendMessageW(paragraph.Handle, 0x84, 0, 0) != -1)
                    throw new InvalidOperationException("About text accepts pointer or keyboard input.");
            }
            if (about.FormBorderStyle != FormBorderStyle.None || all.Any(control => control is ScrollBar or TabControl) ||
                all.OfType<TrayParagraph>().Count() != 5 || all.OfType<CloseGlyphButton>().Count() != 1 ||
                all.OfType<Button>().Any())
                throw new InvalidOperationException("About should fit all its text in one view.");
            CheckCloseGlyph(all.OfType<CloseGlyphButton>().Single());
            about.FitContent(new Size(about.Width, 210));
            var scroll = about.Controls.OfType<Panel>().Single();
            if (about.Height != 210 || !scroll.VerticalScroll.Visible || scroll.HorizontalScroll.Visible)
                throw new InvalidOperationException("About does not fit a short screen with vertical scrolling.");
            scroll.AutoScrollPosition = new Point(0, scroll.DisplayRectangle.Height);
            if (scroll.AutoScrollPosition.Y >= 0)
                throw new InvalidOperationException("About's remaining text cannot be reached by scrolling.");
            about.CancelButton!.PerformClick();
            if (!about.IsDisposed)
                throw new InvalidOperationException("The About close button did not close the panel.");
            Console.WriteLine($"PASS {language}: presets, typed duration, step buttons, validation, fixed About, and rounded tool windows.");
        }

        using var tray = new Tray();
        _ = tray.Menu.Handle;
        var current = new UiStrings(UiStrings.ReadPreference("Language", UiLanguage.English));
        var items = tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item => item.Text == current.Text("Temporary access"));
        if (items.DropDownItems.Count != 3 || tray.IsPolling)
            throw new InvalidOperationException("Temporary access does not have three targets or the tray is polling at idle.");
        CheckToolWindow(tray.Menu);
        foreach (var submenu in Submenus(tray.Menu))
            CheckRounded(submenu);
        Console.WriteLine("PASS: all submenus are rounded, three timer targets are present, and no idle polling.");

        void Capture(Control control, string name, UiLanguage language)
        {
            if (screenshots is not null)
            {
                using var bitmap = new Bitmap(control.Width, control.Height);
                control.DrawToBitmap(bitmap, new Rectangle(Point.Empty, control.Size));
                bitmap.Save(Path.Combine(screenshots, $"{name}-{language}.png"));
            }
        }
    }

    private static void CheckCloseGlyph(CloseGlyphButton close)
    {
        if (close.Cursor != Cursors.Arrow || close.AccessibleRole != AccessibleRole.PushButton)
            throw new InvalidOperationException("The close glyph did not expose a normal pointer and button accessibility.");
        using var bitmap = new Bitmap(close.Width, close.Height);
        int centerX = close.Width / 2, centerY = close.Height / 2;
        SendMessageW(close.Handle, 0x0200, 0, (centerY << 16) | centerX);
        close.DrawToBitmap(bitmap, new Rectangle(Point.Empty, bitmap.Size));
        if (SystemInformation.HighContrast)
            return;

        float limit = 7 * close.DeviceDpi / 96f;
        float stroke = 3 * close.DeviceDpi / 96f;
        for (int y = 0; y < close.Height; y++)
        for (int x = 0; x < close.Width; x++)
        {
            int dx = Math.Abs(x - centerX), dy = Math.Abs(y - centerY);
            if ((dx > limit || dy > limit || Math.Abs(dx - dy) > stroke) && bitmap.GetPixel(x, y).GetBrightness() > 0.60f)
                throw new InvalidOperationException("An extra bright mark was painted outside the close glyph.");
        }
        if (bitmap.GetPixel(centerX, centerY).GetBrightness() < 0.50f)
            throw new InvalidOperationException("The close glyph was not painted.");
    }

    private static async Task CheckAboutFocus()
    {
        using var tray = new Tray();
        var strings = new UiStrings(UiStrings.ReadPreference("Language", UiLanguage.English));
        var aboutItem = tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item =>
            item.Text?.Replace("&", "") == strings.Text("About"));
        using var outside = new Form { ShowInTaskbar = false, Text = "Quiet Switch focus test" };
        outside.Show();

        tray.ShowNow();
        aboutItem.PerformClick();
        var first = CurrentAbout() ?? throw new InvalidOperationException("The modeless About panel did not open.");
        if (first.Modal)
            throw new InvalidOperationException("About blocks other windows.");
        outside.Activate();
        await Task.Delay(150);
        if (CurrentAbout() is not null)
            throw new InvalidOperationException("About stayed open after activating another window.");

        tray.ShowNow();
        if (!tray.Menu.Visible)
            throw new InvalidOperationException("The tray could not reopen after dismissing About.");
        aboutItem.PerformClick();
        if (CurrentAbout() is null)
            throw new InvalidOperationException("About could not reopen.");
        tray.ShowNow();
        if (CurrentAbout() is not null || !tray.Menu.Visible)
            throw new InvalidOperationException("Tray activation did not dismiss About and reopen the controls.");
        aboutItem.PerformClick();
        var third = CurrentAbout() ?? throw new InvalidOperationException("About could not reopen for the pointer test.");
        var close = (Control)third.CancelButton!;
        int center = (close.Height / 2 << 16) | (close.Width / 2);
        SendMessageW(close.Handle, 0x0201, 1, center);
        SendMessageW(close.Handle, 0x0202, 0, center);
        if (CurrentAbout() is not null)
            throw new InvalidOperationException("Clicking the X did not dismiss About.");
        Console.WriteLine("PASS: the plain X, focus loss and tray activation all closed About.");

        Form? CurrentAbout() => Application.OpenForms.OfType<Form>()
            .FirstOrDefault(form => form.Text == strings.Text("About Quiet Switch"));
    }

    private static void CheckSpacing(Control parent)
    {
        var children = parent.Controls.Cast<Control>().Where(control => control.Visible).ToArray();
        for (int i = 0; i < children.Length; i++)
        {
            var child = children[i];
            if (!parent.ClientRectangle.Contains(child.Bounds) ||
                children.Take(i).Any(other => other.Bounds.IntersectsWith(child.Bounds)))
                throw new InvalidOperationException($"{child.GetType().Name} '{child.Text}' is clipped or overlaps inside {parent.GetType().Name}.");
            if (child is Label label && label.GetPreferredSize(new Size(label.Width, 0)).Height > label.Height)
                throw new InvalidOperationException($"Label '{label.Text}' is clipped.");
            CheckSpacing(child);
        }
    }

    private static IEnumerable<ToolStripDropDown> Submenus(ToolStrip strip) =>
        strip.Items.OfType<ToolStripMenuItem>().Where(item => item.HasDropDownItems)
            .SelectMany(item => new[] { item.DropDown }.Concat(Submenus(item.DropDown)));

    private static void CheckRounded(Control control)
    {
        if (control.Region is not { } region || region.IsVisible(0, 0) || !region.IsVisible(control.Width / 2, control.Height / 2))
            throw new InvalidOperationException("The panel does not have rounded corners.");
    }

    private static IEnumerable<Control> Descendants(Control root) =>
        root.Controls.Cast<Control>().SelectMany(control => new[] { control }.Concat(Descendants(control)));

    private static void CheckToolWindow(Control window)
    {
        int style = GetWindowLongW(window.Handle, -20);
        if ((style & 0x80) == 0 || (style & 0x40000) != 0)
            throw new InvalidOperationException("A tray window can appear in the taskbar or Alt+Tab.");
    }

    private static async Task CheckPopup(string destination, TrayTheme theme)
    {
        var workArea = Screen.PrimaryScreen!.WorkingArea;
        var icon = new Rectangle(workArea.Right - 120, workArea.Bottom - 40, 24, 24);
        Point pointer = icon.Location;
        using var tray = new Tray(() => pointer);
        if (tray.IsPolling)
            throw new InvalidOperationException("The tray starts polling before any interaction.");
        tray.BeginHover(icon);
        await Task.Delay(120);
        if (tray.Menu.Visible)
            throw new InvalidOperationException("A brief pass over the icon opened the popup.");
        pointer = workArea.Location;
        await Task.Delay(500);
        if (tray.Menu.Visible)
            throw new InvalidOperationException("The popup opened after the pointer left the icon.");

        pointer = icon.Location;
        tray.BeginHover(icon);

        var rows = tray.Menu.Items.OfType<SwitchMenuItem>().ToArray();
        for (int attempt = 0; attempt < 30 && (!tray.Menu.Visible || rows.Any(row => !row.Enabled)); attempt++)
            await Task.Delay(100);

        if (!tray.Menu.Visible || rows.Length != 4 || rows.Any(row => !row.Enabled))
            throw new InvalidOperationException("The tray popup did not show the device controls and startup option.");
        if (rows.Take(3).Any(row => row.Image is null) ||
            !tray.Menu.Items.OfType<ToolStripMenuItem>().Any(item => item.Text == "A&bout") ||
            !tray.Menu.Items.OfType<ToolStripMenuItem>().Any(item => item.Text == "&Appearance"))
            throw new InvalidOperationException("Device icons, About, or Appearance are missing.");

        if (!AboutDialog.ReadText().Contains("Version 0.1.1", StringComparison.Ordinal) ||
            !AboutDialog.ReadText().Contains("Yamen Alshafai", StringComparison.Ordinal))
            throw new InvalidOperationException("The About release label is missing.");
        tray.Menu.ApplyTheme(theme);

        foreach (var row in rows)
            Console.WriteLine(row.AccessibleName);
        using var bitmap = new Bitmap(tray.Menu.Width, tray.Menu.Height);
        tray.Menu.DrawToBitmap(bitmap, new Rectangle(Point.Empty, bitmap.Size));
        bitmap.Save(destination, System.Drawing.Imaging.ImageFormat.Png);

        pointer = new Point(tray.Menu.Bounds.Left + 10, tray.Menu.Bounds.Top + 10);
        await Task.Delay(600);
        if (!tray.Menu.Visible)
            throw new InvalidOperationException("The popup closed when the pointer entered it.");
        var appearance = tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item => item.Text == "&Appearance");
        appearance.ShowDropDown();
        if (!appearance.DropDown.Visible)
            throw new InvalidOperationException("Appearance submenu did not open.");
        CheckRounded(appearance.DropDown);
        using var submenu = new Bitmap(appearance.DropDown.Width, appearance.DropDown.Height);
        appearance.DropDown.DrawToBitmap(submenu, new Rectangle(Point.Empty, submenu.Size));
        submenu.Save(Path.ChangeExtension(destination, ".appearance.png"), System.Drawing.Imaging.ImageFormat.Png);
        appearance.HideDropDown();
        pointer = workArea.Location;
        await Task.Delay(700);
        if (tray.Menu.Visible || tray.IsPolling)
            throw new InvalidOperationException("The tray popup did not close after the pointer left.");
        Console.WriteLine("PASS: hover popup, visible rounded Appearance submenu, and no polling after departure.");
    }

    private static async Task CheckStartup(string executable)
    {
        using var key = Registry.CurrentUser.CreateSubKey(StartupRegistration.RunKey);
        const string valueName = StartupRegistration.ValueName;
        object? original = key.GetValue(valueName, null, RegistryValueOptions.DoNotExpandEnvironmentNames);
        var originalKind = original is null ? RegistryValueKind.None : key.GetValueKind(valueName);
        var registration = new StartupRegistration(executable);

        try
        {
            key.DeleteValue(valueName, throwOnMissingValue: false);
            var workArea = Screen.PrimaryScreen!.WorkingArea;
            var anchor = new Rectangle(workArea.Right - 120, workArea.Bottom - 40, 24, 24);
            using var tray = new Tray(() => anchor.Location, executable);
            tray.BeginHover(anchor);
            var startup = tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item => item.Text == "&Start with Windows");

            await CheckStatus("Off");
            startup.PerformClick();
            await CheckStatus("On");
            if (registration.Read() != DeviceState.On || !Equals(key.GetValue(valueName), $"\"{executable}\""))
                throw new InvalidOperationException("Start with Windows did not register the quoted executable path.");

            startup.PerformClick();
            await CheckStatus("Off");
            if (key.GetValue(valueName) is not null)
                throw new InvalidOperationException("Turning off startup left the registration behind.");

            var other = new StartupRegistration(Path.Combine(Path.GetDirectoryName(executable)!, "Other Quiet Switch.exe"));
            other.Set(true);
            registration.Set(false);
            if (other.Read() != DeviceState.On)
                throw new InvalidOperationException("Turning off startup removed a different copy.");

            Console.WriteLine("PASS: startup defaults off, can be enabled and disabled from the tray, and targets only the selected copy.");

            async Task CheckStatus(string expected)
            {
                for (int attempt = 0; attempt < 30; attempt++)
                {
                    if (startup.Enabled && startup.ShortcutKeyDisplayString == expected)
                        return;
                    await Task.Delay(100);
                }
                throw new InvalidOperationException($"The startup control did not show {expected}.");
            }
        }
        finally
        {
            if (original is null)
                key.DeleteValue(valueName, throwOnMissingValue: false);
            else
                key.SetValue(valueName, original, originalKind);
        }
    }

    private static async Task CheckAppearance()
    {
        using var key = Registry.CurrentUser.CreateSubKey(@"Software\QuietSwitch");
        object? original = key.GetValue("Theme");
        var originalKind = original is null ? RegistryValueKind.None : key.GetValueKind("Theme");
        try
        {
            var workArea = Screen.PrimaryScreen!.WorkingArea;
            var anchor = new Rectangle(workArea.Right - 120, workArea.Bottom - 40, 24, 24);
            using var tray = new Tray(() => anchor.Location);
            tray.BeginHover(anchor);
            await Task.Delay(600);
            var appearance = tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item => item.Text == "&Appearance");
            appearance.ShowDropDown();
            if (!appearance.DropDown.Visible)
                throw new InvalidOperationException("The appearance submenu did not open.");

            var dark = appearance.DropDownItems.OfType<ToolStripMenuItem>().Single(item => item.Text == "Dark");
            dark.PerformClick();
            if (TrayAppearance.Read() != TrayTheme.Dark || tray.Menu.Palette != TrayPalette.For(TrayTheme.Dark))
                throw new InvalidOperationException("The selected theme did not apply and persist.");

            tray.Menu.Items.OfType<ToolStripMenuItem>().Single(item => item.Text == "A&bout").PerformClick();
            using var dialog = Application.OpenForms.OfType<Form>().FirstOrDefault(form => form.Text == "About Quiet Switch")
                ?? throw new InvalidOperationException("The About dialog did not open.");
            dialog.Close();

            Console.WriteLine("PASS: Appearance opened, Dark applied and persisted, and About opened.");
        }
        finally
        {
            if (original is null)
                key.DeleteValue("Theme", throwOnMissingValue: false);
            else
                key.SetValue("Theme", original, originalKind);
        }
    }

    private static async Task RoundTrip(string name, Func<Task<DeviceState>> read, Func<bool, Task> set)
    {
        var original = await read();
        Console.WriteLine($"{name}: original {original}");
        if (original is not (DeviceState.On or DeviceState.Off))
            throw new InvalidOperationException("The original state must be uniformly on or off to restore it.");

        bool initiallyEnabled = original == DeviceState.On;
        try
        {
            await set(!initiallyEnabled);
            await DeviceStates.VerifyAsync(read, !initiallyEnabled);
            Console.WriteLine($"{name}: verified {(initiallyEnabled ? DeviceState.Off : DeviceState.On)}");
        }
        finally
        {
            await set(initiallyEnabled);
            await DeviceStates.VerifyAsync(read, initiallyEnabled);
            Console.WriteLine($"{name}: restored and verified {original}");
        }
    }
}
