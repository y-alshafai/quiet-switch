using System.Drawing.Drawing2D;

namespace QuietSwitch;

internal sealed class TrayDialog : Form
{
    private readonly TrayPalette palette;
    private TableLayoutPanel? content;
    private Panel? viewport;

    internal TrayDialog(string title, TrayPalette palette, UiStrings strings, Icon icon, Size size)
    {
        this.palette = palette;
        Text = title;
        Icon = icon;
        StartPosition = FormStartPosition.CenterScreen;
        AutoScaleDimensions = new SizeF(96, 96);
        AutoScaleMode = AutoScaleMode.Dpi;
        FormBorderStyle = FormBorderStyle.None;
        ClientSize = size;
        MaximizeBox = false;
        MinimizeBox = false;
        ShowInTaskbar = false;
        RightToLeft = strings.IsRightToLeft ? RightToLeft.Yes : RightToLeft.No;
        RightToLeftLayout = strings.IsRightToLeft;
        BackColor = palette.Surface;
        ForeColor = palette.Text;
        DoubleBuffered = true;
        Padding = new Padding(1);
    }

    protected override CreateParams CreateParams
    {
        get
        {
            var settings = base.CreateParams;
            settings.ExStyle = (settings.ExStyle | 0x80) & ~0x40000;
            return settings;
        }
    }

    protected override void OnSizeChanged(EventArgs e)
    {
        base.OnSizeChanged(e);
        TrayMenu.ApplyCorners(this, 18);
    }

    protected override void OnDpiChanged(DpiChangedEventArgs e)
    {
        base.OnDpiChanged(e);
        TrayMenu.ApplyCorners(this, 18);
        FitContent();
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        base.OnPaint(e);
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        using var shape = TrayMenu.Round(new RectangleF(0.5f, 0.5f, Width - 1, Height - 1), 18 * DeviceDpi / 96f);
        using var pen = new Pen(palette.Border);
        e.Graphics.DrawPath(pen, shape);
    }

    protected override void OnPaintBackground(PaintEventArgs e) =>
        TrayGlass.PaintSurface(e.Graphics, ClientRectangle, palette.Surface, Math.Max(1, 54 * DeviceDpi / 96));

    internal TableLayoutPanel LayoutWithHeader(string title, UiStrings strings, float headingSize = 14, bool scrollIfNeeded = false)
    {
        var layout = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 1, Padding = new Padding(18), BackColor = Color.Transparent };
        content = layout;
        layout.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        var header = new TableLayoutPanel { Dock = DockStyle.Fill, ColumnCount = 2, Margin = new Padding(0, 0, 0, 10), BackColor = Color.Transparent };
        header.ColumnStyles.Add(new ColumnStyle(SizeType.Percent, 100));
        header.ColumnStyles.Add(new ColumnStyle(SizeType.AutoSize));
        var heading = Heading(title, headingSize);
        heading.TextAlign = ContentAlignment.MiddleLeft;
        header.Controls.Add(heading, 0, 0);
        var close = new CloseGlyphButton(palette)
        {
            AccessibleName = strings.Text("Close"), DialogResult = DialogResult.Cancel,
            Size = new Size(33, 30), Margin = new Padding(6, 0, 0, 0), Anchor = AnchorStyles.None
        };
        header.Controls.Add(close, 1, 0);
        layout.Controls.Add(header, 0, 0);
        if (scrollIfNeeded)
        {
            viewport = new Panel { Dock = DockStyle.Fill, AutoScroll = true, BackColor = Color.Transparent };
            layout.Dock = DockStyle.Top;
            viewport.Controls.Add(layout);
            Controls.Add(viewport);
        }
        else
            Controls.Add(layout);
        CancelButton = close;
        return layout;
    }

    protected override void OnLoad(EventArgs e)
    {
        base.OnLoad(e);
        FitContent();
        CenterToScreen();
    }

    internal void FitContent(Size? workArea = null)
    {
        if (content is not { } layout)
            return;

        Size maximum = viewport is null
            ? new Size(ClientSize.Width, int.MaxValue)
            : workArea ?? Screen.FromControl(this).WorkingArea.Size;
        int width = Math.Min(ClientSize.Width, maximum.Width);
        layout.SuspendLayout();
        try
        {
            int height = MeasureRows(width);
            if (viewport is not null)
            {
                if (height > maximum.Height)
                    height = MeasureRows(width - SystemInformation.VerticalScrollBarWidth);
                layout.Height = height - Padding.Vertical;
            }
            ClientSize = new Size(width, Math.Min(height, maximum.Height));
        }
        finally { layout.ResumeLayout(true); }

        int MeasureRows(int width)
        {
            layout.RowStyles.Clear();
            int availableWidth = width - Padding.Horizontal - layout.Padding.Horizontal;
            int height = Padding.Vertical + layout.Padding.Vertical;
            foreach (Control control in layout.Controls)
            {
                int available = Math.Max(1, availableWidth - control.Margin.Horizontal);
                int pixels = control is TrayParagraph paragraph
                    ? paragraph.MeasureHeight(available)
                    : control.GetPreferredSize(new Size(available, 0)).Height;
                int row = pixels + control.Margin.Vertical;
                layout.RowStyles.Add(new RowStyle(SizeType.Absolute, row));
                height += row;
            }
            return height;
        }
    }

    internal static PillButton Action(string text, TrayPalette palette, DialogResult result = DialogResult.None) =>
        new(palette)
        {
            Text = text, AutoSize = true, Padding = new Padding(11, 3, 11, 3), DialogResult = result, BackColor = Color.Transparent,
            Margin = new Padding(0, 0, 9, 5), MinimumSize = new Size(0, 30)
        };

    internal static Label Heading(string text, float size)
    {
        var font = new Font(DefaultFont.FontFamily, Math.Max(size, DefaultFont.SizeInPoints + 2), FontStyle.Bold);
        var label = new Label { Text = text, Font = font, Dock = DockStyle.Fill, AutoSize = true };
        label.Disposed += (_, _) => font.Dispose();
        return label;
    }
}

internal sealed class CloseGlyphButton : Control, IButtonControl
{
    private readonly TrayPalette palette;
    private bool pressed;

    internal CloseGlyphButton(TrayPalette palette)
    {
        this.palette = palette;
        SetStyle(ControlStyles.UserPaint | ControlStyles.AllPaintingInWmPaint | ControlStyles.OptimizedDoubleBuffer |
            ControlStyles.Selectable | ControlStyles.UserMouse, true);
        SetStyle(ControlStyles.StandardClick, false);
        AccessibleRole = AccessibleRole.PushButton;
        Cursor = Cursors.Arrow;
        TabStop = true;
    }

    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    public DialogResult DialogResult { get; set; }

    public void NotifyDefault(bool value) { }

    protected override AccessibleObject CreateAccessibilityInstance() => new CloseGlyphAccessibleObject(this);

    public void PerformClick()
    {
        if (CanSelect)
            OnClick(EventArgs.Empty);
    }

    protected override void OnClick(EventArgs e)
    {
        if (FindForm() is Form form)
            form.DialogResult = DialogResult;
        base.OnClick(e);
    }

    protected override void OnMouseDown(MouseEventArgs e)
    {
        base.OnMouseDown(e);
        if (e.Button == MouseButtons.Left)
        {
            pressed = true;
            Capture = true;
        }
    }

    protected override void OnMouseUp(MouseEventArgs e)
    {
        base.OnMouseUp(e);
        if (e.Button != MouseButtons.Left || !pressed)
            return;

        pressed = false;
        Capture = false;
        if (ClientRectangle.Contains(e.Location))
            PerformClick();
    }

    protected override bool IsInputKey(Keys keyData) =>
        keyData is Keys.Enter or Keys.Space || base.IsInputKey(keyData);

    protected override void OnKeyDown(KeyEventArgs e)
    {
        if (e.KeyData is Keys.Enter or Keys.Space)
        {
            e.SuppressKeyPress = true;
            PerformClick();
        }
        else
            base.OnKeyDown(e);
    }

    protected override void OnGotFocus(EventArgs e)
    {
        base.OnGotFocus(e);
        Invalidate();
    }

    protected override void OnLostFocus(EventArgs e)
    {
        base.OnLostFocus(e);
        Invalidate();
    }

    protected override void OnPaintBackground(PaintEventArgs e)
    {
        // Paint the same glass surface as the dialog behind the bare glyph.
        if (FindForm() is TrayDialog dialog)
        {
            Point location = dialog.PointToClient(PointToScreen(Point.Empty));
            TrayGlass.PaintSurface(e.Graphics, new Rectangle(-location.X, -location.Y, dialog.Width, dialog.Height),
                palette.Surface, Math.Max(1, 54 * DeviceDpi / 96));
        }
        else
            e.Graphics.Clear(palette.Surface);
    }

    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        float scale = DeviceDpi / 96f;
        float x = Width / 2f, y = Height / 2f, arm = 5 * scale;
        using var pen = new Pen(palette.Text, (Focused && ShowFocusCues ? 2.3f : 1.7f) * scale)
        {
            StartCap = LineCap.Round, EndCap = LineCap.Round
        };
        e.Graphics.DrawLine(pen, x - arm, y - arm, x + arm, y + arm);
        e.Graphics.DrawLine(pen, x - arm, y + arm, x + arm, y - arm);
    }

    private sealed class CloseGlyphAccessibleObject(CloseGlyphButton owner) : ControlAccessibleObject(owner)
    {
        public override string? DefaultAction => owner.AccessibleName;
        public override void DoDefaultAction() => owner.PerformClick();
    }
}

internal sealed class PillButton(TrayPalette palette) : Button
{
    [System.ComponentModel.DesignerSerializationVisibility(System.ComponentModel.DesignerSerializationVisibility.Hidden)]
    internal bool Selected { get; set; }

    protected override void OnPaint(PaintEventArgs e)
    {
        e.Graphics.SmoothingMode = SmoothingMode.AntiAlias;
        using var shape = TrayMenu.Round(new RectangleF(1, 1, Width - 2, Height - 2), Height / 2f);
        bool hot = Enabled && ClientRectangle.Contains(PointToClient(Cursor.Position));
        TrayGlass.PaintPill(e.Graphics, shape, ClientRectangle, Selected ? palette.On : hot ? palette.Border : palette.Hover);
        if (Focused && ShowFocusCues)
        {
            using var outline = new Pen(Selected ? palette.Thumb : palette.Text);
            e.Graphics.DrawPath(outline, shape);
        }
        TextRenderer.DrawText(e.Graphics, Text, Font, ClientRectangle,
            !Enabled ? palette.Muted : Selected ? palette.Thumb : palette.Text,
            TextFormatFlags.HorizontalCenter | TextFormatFlags.VerticalCenter | TextFormatFlags.NoPrefix);
    }

    protected override void OnMouseEnter(EventArgs e) { base.OnMouseEnter(e); Invalidate(); }
    protected override void OnMouseLeave(EventArgs e) { base.OnMouseLeave(e); Invalidate(); }
}
