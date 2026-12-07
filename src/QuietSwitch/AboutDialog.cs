using System.ComponentModel;
using System.Diagnostics;

namespace QuietSwitch;

internal static class AboutDialog
{
    internal static string ReadText()
    {
        using var stream = typeof(AboutDialog).Assembly.GetManifestResourceStream("QuietSwitch.About.txt")!;
        using var reader = new StreamReader(stream);
        return reader.ReadToEnd().Trim();
    }

    internal static TrayDialog Create(TrayPalette palette, Icon icon, UiStrings strings)
    {
        var dialog = new TrayDialog(strings.Text("About Quiet Switch"), palette, strings, icon, new Size(524, 337));
        var layout = dialog.LayoutWithHeader("Quiet Switch", strings, 16, scrollIfNeeded: true);
        var font = new Font(dialog.Font.FontFamily, dialog.Font.SizeInPoints + 1, dialog.Font.Style);
        dialog.Disposed += (_, _) => font.Dispose();
        AddText(1, $"{strings.Text("Version 0.1")} · {strings.Text("Built by Yamen Alshafai")}", palette.Muted);
        AddText(2, strings.Text("Open the tray panel to switch Wi-Fi on or off and change Windows camera or microphone access. Privacy Mode turns off camera and microphone access together."), palette.Text);
        AddText(3, strings.Text("Temporary access turns the selected control off at the end of its timer. Keep Quiet Switch running until then. Windows may ask for administrator approval when camera or microphone access changes."), palette.Text);
        AddText(4, strings.Text("The portable edition includes its runtime. Quiet Switch runs locally in the tray without an account, telemetry, or an installed background service. Start with Windows is optional."), palette.Text);
        AddText(5, strings.Text("Quiet Switch is open source under the MIT License."), palette.Muted);
        const string profile = "https://github.com/y-alshafai";
        var github = new LinkLabel
        {
            Text = strings.Text("Designer on GitHub") + " · @y-alshafai",
            LinkColor = palette.On, ActiveLinkColor = palette.Text, VisitedLinkColor = palette.On,
            AutoSize = true, Dock = DockStyle.Fill, Margin = new Padding(3, 0, 3, 8),
            UseMnemonic = false
        };
        github.Links[0].LinkData = profile;
        github.LinkClicked += (_, _) =>
        {
            try { Process.Start(new ProcessStartInfo(profile) { UseShellExecute = true })?.Dispose(); }
            catch (Exception error) when (error is Win32Exception or InvalidOperationException)
            {
                github.Text = strings.Text("Could not open GitHub.") + " " + profile;
                dialog.FitContent();
            }
        };
        layout.Controls.Add(github, 0, 6);
        var close = (CloseGlyphButton)dialog.CancelButton!;
        close.Click += Dismiss;
        dialog.Deactivate += Dismiss;
        dialog.FormClosing += (_, _) => dialog.Deactivate -= Dismiss;
        dialog.ActiveControl = close;
        return dialog;

        void Dismiss(object? sender, EventArgs e) => dialog.Close();

        void AddText(int row, string text, Color color)
        {
            layout.Controls.Add(new TrayParagraph(text, font, color, palette.Surface, strings.IsRightToLeft)
            {
                Margin = new Padding(3, 0, 3, 10)
            }, 0, row);
        }
    }
}
