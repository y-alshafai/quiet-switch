using System.Drawing.Drawing2D;

namespace QuietSwitch;

internal static class DeviceIcons
{
    public static Bitmap Wifi() => Draw((graphics, pen, brush) =>
    {
        graphics.DrawArc(pen, -1, 3, 18, 14, 222, 96);
        graphics.DrawArc(pen, 2, 6, 12, 9, 222, 96);
        graphics.DrawArc(pen, 5, 9, 6, 5, 216, 108);
        graphics.FillEllipse(brush, 7, 12, 2, 2);
    });

    public static Bitmap Camera() => Draw((graphics, pen, _) =>
    {
        graphics.DrawRectangle(pen, 1.5f, 4.5f, 9, 7);
        graphics.DrawLines(pen, [new PointF(10.5f, 6.5f), new(14.5f, 4.5f), new(14.5f, 11.5f), new(10.5f, 9.5f)]);
    });

    public static Bitmap Microphone() => Draw((graphics, pen, _) =>
    {
        using var capsule = new GraphicsPath();
        capsule.AddArc(5.5f, 1.5f, 5, 5, 180, 180);
        capsule.AddArc(5.5f, 5.5f, 5, 5, 0, 180);
        capsule.CloseFigure();
        graphics.DrawPath(pen, capsule);
        graphics.DrawArc(pen, 3.5f, 3.5f, 9, 9, 0, 180);
        graphics.DrawLine(pen, 8, 12.5f, 8, 15);
        graphics.DrawLine(pen, 5.5f, 15, 10.5f, 15);
    });

    private static Bitmap Draw(Action<Graphics, Pen, Brush> draw)
    {
        var bitmap = new Bitmap(16, 16);
        using var graphics = Graphics.FromImage(bitmap);
        graphics.SmoothingMode = SmoothingMode.AntiAlias;
        var color = Color.FromArgb(78, 124, 190);
        using var pen = new Pen(color, 1.5f) { StartCap = LineCap.Round, EndCap = LineCap.Round, LineJoin = LineJoin.Round };
        using var brush = new SolidBrush(color);
        draw(graphics, pen, brush);
        return bitmap;
    }
}
