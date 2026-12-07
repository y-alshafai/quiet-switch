using System.Runtime.InteropServices;
using System.Text;

namespace QuietSwitch;

internal sealed class TrayParagraph : RichTextBox
{
    private const int RequestResize = 0x441;
    private const int SetTypographyOptions = 0x4CA;
    private const int AdvancedTypography = 1;
    private const int NonClientHitTest = 0x84;
    private const int HitTransparent = -1;
    private int measuredHeight;

    internal TrayParagraph(string text, Font font, Color foreground, Color background, bool rtl)
    {
        Font = font;
        ForeColor = foreground;
        BackColor = background;
        RightToLeft = rtl ? RightToLeft.Yes : RightToLeft.No;
        BorderStyle = BorderStyle.None;
        ScrollBars = RichTextBoxScrollBars.None;
        DetectUrls = false;
        ReadOnly = true;
        TabStop = false;
        ShortcutsEnabled = false;
        SetStyle(ControlStyles.Selectable, false);
        AccessibleRole = AccessibleRole.StaticText;
        AccessibleName = text;
        Cursor = Cursors.Arrow;
        Dock = DockStyle.Fill;
        ContentsResized += (_, e) => measuredHeight = e.NewRectangle.Height;

        var escaped = new StringBuilder();
        foreach (char character in text)
            escaped.Append(character is >= ' ' and <= '~' && character is not ('\\' or '{' or '}')
                ? character.ToString()
                : $@"\u{unchecked((short)character)}?");
        string direction = rtl ? @"\rtlpar" : @"\ltrpar";
        Rtf = $@"{{\rtf1\ansi\uc1{{\fonttbl{{\f0 {font.FontFamily.Name};}}}}{{\colortbl;\red{foreground.R}\green{foreground.G}\blue{foreground.B};}}\pard\qj{direction}\f0\fs{(int)Math.Round(font.SizeInPoints * 2)}\cf1 {escaped}}}";
    }

    protected override void WndProc(ref Message message)
    {
        if (message.Msg == NonClientHitTest)
        {
            message.Result = HitTransparent;
            return;
        }
        base.WndProc(ref message);
    }

    protected override void OnHandleCreated(EventArgs e)
    {
        base.OnHandleCreated(e);
        SendMessageW(Handle, SetTypographyOptions, AdvancedTypography, AdvancedTypography);
    }

    internal int MeasureHeight(int width)
    {
        Width = width;
        SendMessageW(Handle, RequestResize, 0, 0);
        return Math.Max(Font.Height, measuredHeight) + 4;
    }

    [DllImport("user32.dll", ExactSpelling = true)]
    private static extern nint SendMessageW(nint window, int message, nint wParam, nint lParam);
}
