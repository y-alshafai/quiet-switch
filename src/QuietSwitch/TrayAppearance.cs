using Microsoft.Win32;

namespace QuietSwitch;

internal enum TrayTheme { System, Light, Dark }

internal static class TrayAppearance
{
    private const string KeyPath = @"Software\QuietSwitch";
    private const string ValueName = "Theme";

    internal static TrayTheme Read()
    {
        using var key = Registry.CurrentUser.OpenSubKey(KeyPath);
        return key?.GetValue(ValueName) switch
        {
            "Light" => TrayTheme.Light,
            "Dark" => TrayTheme.Dark,
            _ => TrayTheme.System
        };
    }

    internal static void Write(TrayTheme theme)
    {
        using var key = Registry.CurrentUser.CreateSubKey(KeyPath);
        key.SetValue(ValueName, theme.ToString(), RegistryValueKind.String);
    }
}

internal sealed record TrayPalette(Color Surface, Color Text, Color Muted, Color Border, Color Hover,
    Color On, Color Off, Color Neutral, Color Thumb)
{
    internal static TrayPalette For(TrayTheme theme)
    {
        if (SystemInformation.HighContrast)
            return new(SystemColors.Menu, SystemColors.MenuText, SystemColors.MenuText,
                SystemColors.WindowFrame, SystemColors.ControlLight, SystemColors.Highlight,
                SystemColors.GrayText, SystemColors.GrayText, SystemColors.Window);

#pragma warning disable WFO5001 // Use the Windows system color context only in System mode.
        bool dark = theme == TrayTheme.Dark ||
            (theme == TrayTheme.System && Application.IsDarkModeEnabled);
#pragma warning restore WFO5001
        return dark
            ? new(Hex(0x122A2E), Hex(0xE3F3F1), Hex(0xB6CECF), Hex(0x38575A),
                Hex(0x244249), Hex(0x78C7AE), Hex(0xECA29E), Hex(0x748D91), Hex(0x122A2E))
            : new(Hex(0xF4FAF9), Hex(0x182A2C), Hex(0x486064), Hex(0xCFDEDC),
                Hex(0xE1F0EF), Hex(0x357D60), Hex(0xAB4B4D), Hex(0x6E8184), Color.White);
    }

    private static Color Hex(int rgb) => Color.FromArgb(255, (rgb >> 16) & 255, (rgb >> 8) & 255, rgb & 255);
}
