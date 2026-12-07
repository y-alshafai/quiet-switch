using System.ComponentModel;
using System.Diagnostics;
using Microsoft.Win32;

namespace QuietSwitch;

internal enum PrivacyTarget
{
    Camera,
    Microphone
}

internal static class PrivacyAccess
{
    private const string ConsentStore = @"SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

    public static DeviceState Read(PrivacyTarget target)
    {
        using var machine = OpenMachineRegistry();
        using var capability = machine.OpenSubKey(PathFor(target));
        return capability?.GetValue("Value") switch
        {
            "Allow" => DeviceState.On,
            "Deny" => DeviceState.Off,
            _ => DeviceState.Unavailable
        };
    }

    public static async Task SetAsync(PrivacyTarget target, bool enabled)
    {
        // Run the same elevated Windows Settings action used for device-wide consent.
        // This also updates the active privacy service on builds that use its database.
        string systemDirectory = Environment.Is64BitOperatingSystem && !Environment.Is64BitProcess
            ? Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "Sysnative")
            : Environment.SystemDirectory;
        string executable = Path.Combine(systemDirectory, "SystemSettingsAdminFlows.exe");
        if (!File.Exists(executable))
            throw new InvalidOperationException("This version of Windows lacks the device-wide privacy action.");

        try
        {
            using var settings = Process.Start(new ProcessStartInfo
            {
                FileName = executable,
                Arguments = $"SetCamSystemGlobal {CapabilityFor(target)} {(enabled ? 1 : 0)}",
                UseShellExecute = true,
                Verb = "runas"
            }) ?? throw new InvalidOperationException("Could not start the Windows privacy action.");
            await settings.WaitForExitAsync();
            if (settings.ExitCode != 0)
                throw new InvalidOperationException($"Windows privacy settings returned error 0x{settings.ExitCode:X8}.");
        }
        catch (Win32Exception error) when (error.NativeErrorCode == 1223)
        {
            throw new InvalidOperationException("Administrator approval was canceled.");
        }
    }

    private static RegistryKey OpenMachineRegistry() =>
        RegistryKey.OpenBaseKey(RegistryHive.LocalMachine,
            Environment.Is64BitOperatingSystem ? RegistryView.Registry64 : RegistryView.Registry32);

    private static string PathFor(PrivacyTarget target) => $@"{ConsentStore}\{CapabilityFor(target)}";

    private static string CapabilityFor(PrivacyTarget target) => target switch
    {
        PrivacyTarget.Camera => "webcam",
        PrivacyTarget.Microphone => "microphone",
        _ => throw new ArgumentOutOfRangeException(nameof(target))
    };
}
