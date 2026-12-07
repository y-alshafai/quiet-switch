using QuietSwitch;

Expect(DeviceState.Unavailable, DeviceStates.Combine([]));
Expect(DeviceState.Off, DeviceStates.Combine([false, false]));
Expect(DeviceState.On, DeviceStates.Combine([true, true]));
Expect(DeviceState.Mixed, DeviceStates.Combine([true, false]));
Expect(DeviceState.Mixed, DeviceStates.Combine([false, true]));
Expect<bool?>(null, DeviceState.Unavailable.ToggleTarget());
Expect<bool?>(true, DeviceState.Off.ToggleTarget());
Expect<bool?>(false, DeviceState.On.ToggleTarget());
Expect<bool?>(false, DeviceState.Mixed.ToggleTarget());

int reads = 0;
await DeviceStates.VerifyAsync(() => Task.FromResult(++reads == 2 ? DeviceState.Off : DeviceState.On), false);
Expect(2, reads);

try
{
    await DeviceStates.VerifyAsync(() => Task.FromResult(DeviceState.Mixed), true);
    throw new Exception("A mixed state was incorrectly accepted.");
}
catch (InvalidOperationException error) when (error.Message == "Windows did not confirm the requested state.")
{
    Console.WriteLine("PASS: state aggregation, toggle direction, delayed confirmation and timeout");
}

static void Expect<T>(T expected, T actual)
{
    if (!EqualityComparer<T>.Default.Equals(expected, actual))
        throw new Exception($"Expected {expected}, got {actual}.");
}
