using System.Drawing.Drawing2D;

namespace QuietSwitch;

internal static class TrayGlass
{
    internal static void PaintSurface(Graphics graphics, Rectangle bounds, Color surface, int height)
    {
        using var background = new SolidBrush(surface);
        graphics.FillRectangle(background, bounds);
        if (SystemInformation.HighContrast || bounds.Width < 1 || bounds.Height < 1)
            return;

        var top = new Rectangle(bounds.X, bounds.Y, bounds.Width, Math.Min(height, bounds.Height));
        using var sheen = new LinearGradientBrush(top, Color.FromArgb(surface.GetBrightness() < 0.5f ? 31 : 125, Color.White),
            Color.FromArgb(0, Color.White), LinearGradientMode.Vertical);
        graphics.FillRectangle(sheen, top);
    }

    internal static void PaintPill(Graphics graphics, GraphicsPath shape, Rectangle bounds, Color color)
    {
        using var fill = new SolidBrush(color);
        graphics.FillPath(fill, shape);
        if (SystemInformation.HighContrast || bounds.Width < 1 || bounds.Height < 1)
            return;

        using var sheen = new LinearGradientBrush(bounds, Color.FromArgb(41, Color.White),
            Color.FromArgb(0, Color.White), LinearGradientMode.Vertical);
        graphics.FillPath(sheen, shape);
    }
}
