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
        {
            EventHandler? show = null;
            show = (_, _) =>
            {
                Application.Idle -= show;
                tray.ShowNow();
            };
            Application.Idle += show;
        }
        Application.Run(tray);
        return 0;
    }

}
