namespace QuietSwitch;

internal enum DeviceState
{
    Unavailable,
    Off,
    On,
    Mixed
}

internal static class DeviceStates
{
    public static DeviceState Combine(IEnumerable<bool> states)
    {
        using var items = states.GetEnumerator();
        if (!items.MoveNext())
            return DeviceState.Unavailable;

        bool first = items.Current;
        while (items.MoveNext())
            if (items.Current != first)
                return DeviceState.Mixed;

        return first ? DeviceState.On : DeviceState.Off;
    }

    public static bool? ToggleTarget(this DeviceState state) => state switch
    {
        DeviceState.On or DeviceState.Mixed => false,
        DeviceState.Off => true,
        _ => null
    };

    public static async Task VerifyAsync(Func<Task<DeviceState>> read, bool enabled)
    {
        var expected = enabled ? DeviceState.On : DeviceState.Off;
        for (int attempt = 0; attempt < 12; attempt++)
        {
            if (await read() == expected)
                return;
            await Task.Delay(250);
        }

        throw new InvalidOperationException("Windows did not confirm the requested state.");
    }
}
