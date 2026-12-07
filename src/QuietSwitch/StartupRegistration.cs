using Microsoft.Win32;

namespace QuietSwitch;

internal sealed class StartupRegistration(string executablePath)
{
    internal const string RunKey = @"Software\Microsoft\Windows\CurrentVersion\Run";
    internal const string ValueName = "QuietSwitch";

    private string Command => $"\"{executablePath}\"";

    public DeviceState Read()
    {
        using var key = Registry.CurrentUser.OpenSubKey(RunKey);
        return IsThisCopy(key?.GetValue(ValueName)) ? DeviceState.On : DeviceState.Off;
    }

    public void Set(bool enabled)
    {
        if (enabled && Command.Length > 260)
            throw new InvalidOperationException("Move Quiet Switch to a shorter folder path first.");

        using var key = enabled ? Registry.CurrentUser.CreateSubKey(RunKey)
            : Registry.CurrentUser.OpenSubKey(RunKey, writable: true);
        if (enabled)
            key!.SetValue(ValueName, Command, RegistryValueKind.String);
        else if (key is not null && IsThisCopy(key.GetValue(ValueName)))
            key.DeleteValue(ValueName, throwOnMissingValue: false);
    }

    private bool IsThisCopy(object? configuredCommand) =>
        configuredCommand is string command && string.Equals(command, Command, StringComparison.OrdinalIgnoreCase);
}
