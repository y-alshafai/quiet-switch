using System.Drawing.Drawing2D;

namespace QuietSwitch;

internal sealed class TrayMenu : ToolStripDropDown
{
    private const float CornerRadius = 18;
    internal TrayPalette Palette { get; private set; } = TrayPalette.For(TrayTheme.System);
    internal int Scale(int pixels) => (int)Math.Round(pixels * DeviceDpi / 96d);
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    internal int ContentWidthDip { get; set; } = 255;
    internal int ContentWidth => Scale(ContentWidthDip);
    internal bool IsRtl => RightToLeft == RightToLeft.Yes;

    protected override CreateParams CreateParams
    {
        get
        {
            var settings = base.CreateParams;
            // A notification-area popup is a tool window, never an app taskbar button.
            settings.ExStyle = (settings.ExStyle | 0x80) & ~0x40000;
            return settings;
        }
    }

    protected override bool ProcessDialogKey(Keys keyData)
    {
        if (keyData != Keys.Escape)
            return base.ProcessDialogKey(keyData);
        Close();
        return true;
    }

    internal int Mirror(int left, int width, int fullWidth) => IsRtl ? fullWidth - left - width : left;

    public TrayMenu()
    {
        LayoutStyle = ToolStripLayoutStyle.Flow;
        var flow = (FlowLayoutSettings)LayoutSettings!;
        flow.FlowDirection = FlowDirection.TopDown;
        flow.WrapContents = false;
        Padding = new Padding(7);
        ShowItemToolTips = true;
        ApplyTheme(TrayTheme.System);
    }

    internal void ApplyTheme(TrayTheme theme)
    {
        Palette = TrayPalette.For(theme);
        BackColor = Palette.Surface;
        ForeColor = Palette.Text;
        Renderer = new TrayRenderer(Palette);
        Invalidate(true);
    }

    protected override void OnSizeChanged(EventArgs e)
    {
        base.OnSizeChanged(e);
        ApplyCorners(this, CornerRadius);
    }

    internal static void ApplyCorners(Control control, float radius)
    {
        if (control.Width <= 0 || control.Height <= 0)
            return;
        using var shape = Round(new RectangleF(0, 0, control.Width, control.Height), radius * control.DeviceDpi / 96f);
        var old = control.Region;
        control.Region = new Region(shape);
        old?.Dispose();
    }

    internal static GraphicsPath Round(RectangleF rect, float radius)
    {
        var path = new GraphicsPath();
        float arc = Math.Min(radius * 2, Math.Min(rect.Width, rect.Height));
        path.AddArc(rect.Left, rect.Top, arc, arc, 180, 90);
        path.AddArc(rect.Right - arc, rect.Top, arc, arc, 270, 90);
        path.AddArc(rect.Right - arc, rect.Bottom - arc, arc, arc, 0, 90);
        path.AddArc(rect.Left, rect.Bottom - arc, arc, arc, 90, 90);
        path.CloseFigure();
        return path;
    }

    private sealed class TrayRenderer(TrayPalette palette) : ToolStripProfessionalRenderer
    {
        protected override void OnRenderToolStripBackground(ToolStripRenderEventArgs e) =>
            TrayGlass.PaintSurface(e.Graphics, e.ToolStrip.ClientRectangle, palette.Surface,
                Math.Max(1, 54 * e.ToolStrip.DeviceDpi / 96));

        protected override void OnRenderToolStripBorder(ToolStripRenderEventArgs e)
        {
            using var border = new Pen(palette.Border);
            if (e.ToolStrip is ToolStripDropDown menu && menu.Width > 1 && menu.Height > 1)
            {
                e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
                using var shape = Round(new RectangleF(0.5f, 0.5f, menu.Width - 1, menu.Height - 1),
                    (menu is TrayMenu ? CornerRadius : 13) * menu.DeviceDpi / 96f);
                e.Graphics.DrawPath(border, shape);
            }
            else
            {
                var bounds = e.ToolStrip.ClientRectangle;
                e.Graphics.DrawRectangle(border, 0, 0, bounds.Width - 1, bounds.Height - 1);
            }
        }

        protected override void OnRenderMenuItemBackground(ToolStripItemRenderEventArgs e)
        {
            if (!e.Item.Selected)
                return;
            using var fill = new SolidBrush(palette.Hover);
            using var shape = Round(new RectangleF(2, 0, e.Item.Width - 4, e.Item.Height),
                9 * (e.ToolStrip?.DeviceDpi ?? 96) / 96f);
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            e.Graphics.FillPath(fill, shape);
        }

        protected override void OnRenderItemText(ToolStripItemTextRenderEventArgs e)
        {
            e.TextColor = e.Item.Enabled ? palette.Text : palette.Muted;
            base.OnRenderItemText(e);
        }

        protected override void OnRenderArrow(ToolStripArrowRenderEventArgs e)
        {
            e.ArrowColor = palette.Muted;
            base.OnRenderArrow(e);
        }

        protected override void OnRenderItemCheck(ToolStripItemImageRenderEventArgs e)
        {
            var bounds = e.ImageRectangle;
            float scale = (e.ToolStrip?.DeviceDpi ?? 96) / 96f;
            float x = bounds.Left + bounds.Width / 2f;
            float y = bounds.Top + bounds.Height / 2f;
            e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
            using var pen = new Pen(palette.Text, 1.5f * scale)
            {
                StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round
            };
            e.Graphics.DrawLines(pen, [new PointF(x - 4 * scale, y), new PointF(x - scale, y + 3 * scale),
                new PointF(x + 4 * scale, y - 3 * scale)]);
        }

        protected override void OnRenderSeparator(ToolStripSeparatorRenderEventArgs e)
        {
            using var pen = new Pen(palette.Border);
            e.Graphics.DrawLine(pen, 8, e.Item.Height / 2, e.Item.Width - 8, e.Item.Height / 2);
        }

        protected override void OnRenderImageMargin(ToolStripRenderEventArgs e) { }
    }
}

internal sealed class SwitchMenuItem(string english, Image? image, TrayMenu menu)
    : ToolStripMenuItem(english, image)
{
    private DeviceState? state;
    private string label = english;
    private bool changing;
    private int Scale(int pixels) => menu.Scale(pixels);

    internal void SetState(DeviceState value, string localizedLabel, string status, bool pending)
    {
        state = value;
        label = localizedLabel;
        changing = pending;
        Text = label == "Start with Windows" ? "&Start with Windows" : label;
        ShortcutKeyDisplayString = status;
        AccessibleName = $"{label}, {status}";
        CheckState = value switch
        {
            DeviceState.On => CheckState.Checked,
            DeviceState.Mixed => CheckState.Indeterminate,
            _ => CheckState.Unchecked
        };
        Invalidate();
    }

    public override Size GetPreferredSize(Size constrainingSize) => new(menu.ContentWidth, Scale(35));

    protected override void OnPaint(PaintEventArgs e)
    {
        var palette = menu.Palette;
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        if (Selected && Enabled)
        {
            using var background = new SolidBrush(palette.Hover);
            using var area = TrayMenu.Round(new RectangleF(1, 1, Width - 2, Height - 2), Scale(11));
            e.Graphics.FillPath(background, area);
        }

        Rectangle Position(int x, int y, int width, int height) =>
            new(menu.Mirror(x, width, Width), y, width, height);
        if (Image is not null)
            e.Graphics.DrawImage(Image, Position(Scale(10), (Height - Scale(16)) / 2, Scale(16), Scale(16)));

        const TextFormatFlags flags = TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine |
            TextFormatFlags.NoPadding | TextFormatFlags.NoPrefix;
        var rtl = menu.IsRtl ? TextFormatFlags.RightToLeft : 0;
        TextRenderer.DrawText(e.Graphics, label, Font, Position(Scale(34), 0, Width - Scale(128), Height),
            Enabled ? palette.Text : palette.Muted, flags | rtl | TextFormatFlags.EndEllipsis |
            (menu.IsRtl ? TextFormatFlags.Right : 0));
        TextRenderer.DrawText(e.Graphics, ShortcutKeyDisplayString ?? "…", Font,
            Position(Width - Scale(123), 0, Scale(75), Height), palette.Muted,
            flags | rtl | TextFormatFlags.EndEllipsis | (menu.IsRtl ? 0 : TextFormatFlags.Right));

        int left = menu.Mirror(Width - Scale(42), Scale(32), Width);
        int top = (Height - Scale(16)) / 2;
        var track = new RectangleF(left, top, Scale(32), Scale(16));
        using var shape = TrayMenu.Round(track, Scale(8));
        using var color = new SolidBrush((changing ? null : state) switch
        {
            DeviceState.On => palette.On,
            DeviceState.Off => palette.Off,
            _ => palette.Neutral
        });
        e.Graphics.FillPath(color, shape);

        int offset = state switch { DeviceState.On => 20, DeviceState.Mixed => 12, _ => 4 };
        if (menu.IsRtl)
            offset = 24 - offset;
        using var knob = new SolidBrush(palette.Thumb);
        e.Graphics.FillEllipse(knob, left + Scale(offset), top + Scale(4), Scale(8), Scale(8));
    }
}

internal sealed class TrayActionItem(string text, TrayMenu menu, EventHandler? action = null)
    : ToolStripMenuItem(text, null, action)
{
    public override Size GetPreferredSize(Size constrainingSize) => new(menu.ContentWidth, menu.Scale(24));

    protected override void OnPaint(PaintEventArgs e)
    {
        var palette = menu.Palette;
        menu.Renderer.DrawMenuItemBackground(new ToolStripItemRenderEventArgs(e.Graphics, this));
        int textWidth = Width - menu.Scale(60);
        var bounds = new Rectangle(menu.Mirror(menu.Scale(34), textWidth, Width), 0, textWidth, Height);
        TextRenderer.DrawText(e.Graphics, Text, Font, bounds, Enabled ? palette.Text : palette.Muted,
            TextFormatFlags.VerticalCenter | TextFormatFlags.SingleLine | TextFormatFlags.NoPadding | TextFormatFlags.EndEllipsis |
            (menu.IsRtl ? TextFormatFlags.RightToLeft | TextFormatFlags.Right : 0));

        if (HasDropDownItems)
        {
            int right = menu.IsRtl ? menu.Scale(12) : Width - menu.Scale(12);
            float center = Height / 2f;
            int arrow = menu.Scale(4);
            int side = menu.IsRtl ? right + arrow : right - arrow;
            using var pen = new Pen(palette.Muted, menu.Scale(1)) { LineJoin = LineJoin.Round };
            e.Graphics.DrawLines(pen, [new PointF(side, center - arrow),
                new(right, center), new(side, center + arrow)]);
        }
    }
}

internal sealed class TrayDivider(TrayMenu menu) : ToolStripSeparator
{
    public override Size GetPreferredSize(Size constrainingSize) => new(menu.ContentWidth, menu.Scale(7));
}
