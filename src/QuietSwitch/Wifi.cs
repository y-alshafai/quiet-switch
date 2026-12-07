using Windows.Devices.Radios;

namespace QuietSwitch;

internal static class Wifi
{
    public static async Task<Radio[]> GetRadiosAsync() =>
        (await Radio.GetRadiosAsync()).Where(radio => radio.Kind == RadioKind.WiFi).ToArray();

    public static async Task<DeviceState> ReadAsync()
    {
        var radios = await GetRadiosAsync();
        // Windows reports hardware- or policy-disabled radios separately from software-off.
        if (radios.Any(radio => radio.State is not (RadioState.On or RadioState.Off)))
            return DeviceState.Unavailable;
        return DeviceStates.Combine(radios.Select(radio => radio.State == RadioState.On));
    }

    public static async Task SetAsync(bool enabled)
    {
        var access = await Radio.RequestAccessAsync();
        if (access != RadioAccessStatus.Allowed)
            throw new InvalidOperationException($"Windows denied Wi-Fi control ({access}).");

        var radios = await GetRadiosAsync();
        if (radios.Length == 0 || radios.Any(radio => radio.State is not (RadioState.On or RadioState.Off)))
            throw new InvalidOperationException("A controllable Wi-Fi radio is unavailable.");

        var target = enabled ? RadioState.On : RadioState.Off;
        int failures = 0;
        foreach (var radio in radios.Where(radio => radio.State != target))
            if (await radio.SetStateAsync(target) != RadioAccessStatus.Allowed)
                failures++;

        if (failures > 0)
            throw new InvalidOperationException("Windows refused to change one or more Wi-Fi radios.");
    }
}
