using System.Drawing.Drawing2D;

namespace QuietSwitch;

internal static class DurationDialog
{
    internal const int MaximumMinutes = 24 * 60;

    // Cancel returns null. End now returns zero.
    internal static int? Choose(IWin32Window owner, TrayPalette palette, Icon icon, UiStrings strings,
        string device, int initialMinutes, bool active)
    {
        using var dialog = Create(palette, icon, strings, device, initialMinutes, active, out var input);
        return dialog.ShowDialog(owner) switch
        {
            DialogResult.OK => int.Parse(input.Text, strings.Culture),
            DialogResult.Yes => 0,
            _ => null
        };
    }

    internal static TrayDialog Create(TrayPalette palette, Icon icon, UiStrings strings,
        string device, int initialMinutes, bool active, out TextBox input)
    {
        var dialog = new TrayDialog(strings.Text("Temporary access"), palette, strings, icon, new Size(412, 280));
        var layout = dialog.LayoutWithHeader(device, strings);
        string note = strings.Text("Access turns off when the timer ends. Keep Quiet Switch running.");
        var explanation = new Label
        {
            Text = note, Dock = DockStyle.Fill, ForeColor = palette.Muted,
            AutoSize = true, Margin = new Padding(3, 0, 3, 12)
        };
        var label = new Label
        {
            Text = strings.Text("Minutes"), AutoSize = true, ForeColor = palette.Text, MinimumSize = new Size(110, 0),
            Margin = new Padding(3)
        };
        var unit = new FlowLayoutPanel { Dock = DockStyle.Fill, WrapContents = false, Margin = Padding.Empty };
        unit.Controls.Add(label);

        int initial = Math.Clamp(initialMinutes, 1, MaximumMinutes);
        var duration = new TextBox
        {
            Text = initial.ToString(strings.Culture),
            BorderStyle = BorderStyle.None, BackColor = palette.Hover, ForeColor = palette.Text,
            TextAlign = HorizontalAlignment.Center, Dock = DockStyle.Top,
            AccessibleName = strings.Text("Minutes")
        };
        input = duration;
        var field = new Panel
        {
            Size = new Size(Math.Max(72, TextRenderer.MeasureText("1440", duration.Font).Width + 24),
                Math.Max(30, duration.PreferredHeight + 14)),
            Padding = new Padding(10, 7, 10, 7), BackColor = palette.Surface,
            Margin = new Padding(0, 0, 9, 0)
        };
        field.Paint += (_, e) =>
        {
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using var shape = TrayMenu.Round(field.ClientRectangle, field.Height / 2f);
            using var fill = new SolidBrush(palette.Hover);
            e.Graphics.FillPath(fill, shape);
        };
        field.Controls.Add(duration);
        var number = new FlowLayoutPanel { Dock = DockStyle.Fill, WrapContents = false, Margin = new Padding(3, 0, 3, 12) };
        AddStep("−", "Decrease minutes", -1);
        number.Controls.Add(field);
        AddStep("+", "Increase minutes", 1);

        var presets = new FlowLayoutPanel { Dock = DockStyle.Fill, Margin = new Padding(3, 0, 3, 7) };
        var chips = new Dictionary<int, PillButton>();
        foreach (int minutes in new[] { 5, 10, 20, 30 })
        {
            var preset = TrayDialog.Action(minutes.ToString(strings.Culture), palette);
            preset.AccessibleName = strings.Format("{0} minutes", minutes);
            preset.Click += (_, _) => duration.Text = minutes.ToString(strings.Culture);
            chips.Add(minutes, preset);
            presets.Controls.Add(preset);
        }
        var endTime = new Label { ForeColor = palette.Muted, AutoSize = true, Dock = DockStyle.Fill, Margin = new Padding(3, 0, 3, 12) };
        duration.TextChanged += (_, _) =>
        {
            UpdateDuration();
            if (dialog.Visible)
                dialog.FitContent();
        };
        UpdateDuration();

        var actions = new FlowLayoutPanel { Dock = DockStyle.Fill, FlowDirection = FlowDirection.RightToLeft, Margin = Padding.Empty };
        var start = TrayDialog.Action(strings.Text(active ? "Update timer" : "Start timer"), palette);
        start.Selected = true;
        start.Click += (_, _) =>
        {
            if (TryMinutes(out _))
                dialog.DialogResult = DialogResult.OK;
            else
            {
                duration.Focus();
                duration.SelectAll();
            }
        };
        actions.Controls.Add(start);
        if (active)
            actions.Controls.Add(TrayDialog.Action(strings.Text("End now"), palette, DialogResult.Yes));

        layout.Controls.Add(explanation, 0, 1);
        layout.Controls.Add(unit, 0, 2);
        layout.Controls.Add(number, 0, 3);
        layout.Controls.Add(presets, 0, 4);
        layout.Controls.Add(endTime, 0, 5);
        layout.Controls.Add(actions, 0, 6);
        dialog.AcceptButton = start;
        dialog.ActiveControl = duration;
        dialog.Shown += (_, _) => duration.SelectAll();
        return dialog;

        bool TryMinutes(out int value) =>
            int.TryParse(duration.Text, System.Globalization.NumberStyles.Integer, strings.Culture, out value)
            && value is >= 1 and <= MaximumMinutes;

        void AddStep(string symbol, string accessibleName, int change)
        {
            var button = TrayDialog.Action(symbol, palette);
            button.AccessibleName = strings.Text(accessibleName);
            button.AutoSizeMode = AutoSizeMode.GrowAndShrink;
            button.MinimumSize = new Size(34, field.Height);
            button.Padding = new Padding(4, 0, 4, 0);
            button.Margin = new Padding(0, 0, 9, 0);
            button.Click += (_, _) =>
            {
                int current = int.TryParse(duration.Text, out int typed) ? Math.Clamp(typed, 1, MaximumMinutes) : initial;
                duration.Text = Math.Clamp(current + change, 1, MaximumMinutes).ToString(strings.Culture);
            };
            number.Controls.Add(button);
        }

        void UpdateDuration()
        {
            bool valid = TryMinutes(out int minutes);
            DateTimeOffset now = DateTimeOffset.Now;
            DateTimeOffset end = now.AddMinutes(valid ? minutes : 0).ToLocalTime();
            endTime.Text = valid
                ? strings.Format("Ends around {0}", end.ToString(end.Date == now.Date ? "t" : "g", strings.Culture))
                : strings.Text("Enter a duration from 1 to 1440 minutes.");
            endTime.ForeColor = valid ? palette.Muted : palette.Off;
            foreach (var (value, chip) in chips)
            {
                chip.Selected = minutes == value;
                chip.Invalidate();
            }
        }
    }
}
