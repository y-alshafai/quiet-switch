namespace QuietSwitch;

internal static class Program
{
    [STAThread]
    private static int Main(string[] args)
    {
        if (args is not ([] or ["--show"]))
            return 2;

        using var singleInstance = new Mutex(true, @"Local\QuietSwitch.Tray", out bool created);
        if (!created)
            return 0;

        ApplicationConfiguration.Initialize();
        Application.SetColorMode(SystemColorMode.System);
        using var tray = new Tray();
        if (args is ["--show"])
            Application.Idle += ShowOnIdle;

        Application.Run(tray);
        return 0;

        void ShowOnIdle(object? sender, EventArgs e)
        {
            Application.Idle -= ShowOnIdle;
            tray.ShowNow();
        }
    }
}
