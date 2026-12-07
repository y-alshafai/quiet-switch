using System.ComponentModel;
using System.Runtime.InteropServices;

namespace QuietSwitch;

internal sealed class ShellTrayIcon : NativeWindow, IWin32Window, IDisposable
{
    private const int Callback = 0x8001;
    private const int MouseMove = 0x0200;
    private const int LeftButtonUp = 0x0202;
    private const int ContextMenu = 0x007b;
    private const int Select = 0x0400;
    private const int KeySelect = 0x0401;
    private const int PopupOpen = 0x0406;
    private const uint Add = 0;
    private const uint Modify = 1;
    private const uint Delete = 2;
    private const uint SetVersion = 4;
    private const uint MessageFlag = 1;
    private const uint IconFlag = 2;
    private const uint TipFlag = 4;
    private const uint InfoFlag = 16;
    private const uint IconId = 1;
    private readonly uint taskbarCreated = RegisterWindowMessageW("TaskbarCreated");
    private readonly Icon icon;
    private PanelShortcut shortcut;

    public event Action? Hover;
    public event Action? Activate;

    public ShellTrayIcon(Icon icon)
    {
        this.icon = icon;
        CreateHandle(new CreateParams { ExStyle = 0x80 });
        if (!Register())
        {
            Dispose();
            throw new Win32Exception("Could not add Quiet Switch to the notification area.");
        }
    }

    private bool Register()
    {
        var data = NewData();
        data.Flags = MessageFlag | IconFlag | TipFlag;
        data.CallbackMessage = Callback;
        data.Icon = icon.Handle;
        data.Tip = "Quiet Switch";
        if (!Shell_NotifyIconW(Add, ref data))
            return false;
        data.Version = 4;
        return Shell_NotifyIconW(SetVersion, ref data);
    }

    public Rectangle Bounds
    {
        get
        {
            var identifier = new IconIdentifier
            {
                Size = (uint)Marshal.SizeOf<IconIdentifier>(),
                Window = Handle,
                Id = IconId
            };
            return Shell_NotifyIconGetRect(ref identifier, out var rect) == 0
                ? Rectangle.FromLTRB(rect.Left, rect.Top, rect.Right, rect.Bottom)
                : Rectangle.Empty;
        }
    }

    public void ShowWarning(string title, string text)
    {
        var data = NewData();
        data.Flags = InfoFlag;
        data.InfoTitle = title[..Math.Min(title.Length, 63)];
        data.Info = text[..Math.Min(text.Length, 255)];
        data.InfoFlags = 2;
        Shell_NotifyIconW(Modify, ref data);
    }

    protected override void WndProc(ref Message message)
    {
        if (message.Msg == 0x0312 && message.WParam == 1)
            Activate?.Invoke();
        else if (message.Msg == Callback)
        {
            switch ((int)message.LParam & 0xffff)
            {
                case MouseMove:
                case PopupOpen:
                    Hover?.Invoke();
                    break;
                case LeftButtonUp:
                case Select:
                case KeySelect:
                case ContextMenu:
                    Activate?.Invoke();
                    break;
            }
        }
        else if (taskbarCreated != 0 && message.Msg == taskbarCreated)
        {
            Register();
        }

        base.WndProc(ref message);
    }

    public void Dispose()
    {
        if (Handle == 0)
            return;

        TrySetShortcut(PanelShortcut.Off);
        var data = NewData();
        Shell_NotifyIconW(Delete, ref data);
        DestroyHandle();
    }

    internal bool TrySetShortcut(PanelShortcut choice)
    {
        if (choice == shortcut)
            return true;
        var old = shortcut;
        if (old != PanelShortcut.Off)
            UnregisterHotKey(Handle, 1);
        shortcut = PanelShortcut.Off;
        if (choice == PanelShortcut.Off || Register(choice))
        {
            shortcut = choice;
            return true;
        }
        if (old != PanelShortcut.Off && Register(old))
            shortcut = old;
        return false;
    }

    private bool Register(PanelShortcut choice) =>
        RegisterHotKey(Handle, 1, 0x4000u | (choice == PanelShortcut.CtrlAltQ ? 3u : 6u), 0x51);

    private IconData NewData() => new()
    {
        Size = (uint)Marshal.SizeOf<IconData>(),
        Window = Handle,
        Id = IconId,
        Tip = "",
        Info = "",
        InfoTitle = ""
    };

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    private struct IconData
    {
        public uint Size;
        public nint Window;
        public uint Id;
        public uint Flags;
        public uint CallbackMessage;
        public nint Icon;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 128)] public string Tip;
        public uint State;
        public uint StateMask;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 256)] public string Info;
        public uint Version;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 64)] public string InfoTitle;
        public uint InfoFlags;
        public Guid Guid;
        public nint BalloonIcon;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct IconIdentifier
    {
        public uint Size;
        public nint Window;
        public uint Id;
        public Guid Guid;
    }

    [StructLayout(LayoutKind.Sequential)]
    private struct NativeRect
    {
        public int Left, Top, Right, Bottom;
    }

    [DllImport("shell32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool Shell_NotifyIconW(uint action, ref IconData data);

    [DllImport("shell32.dll", ExactSpelling = true)]
    private static extern int Shell_NotifyIconGetRect(ref IconIdentifier identifier, out NativeRect rect);

    [DllImport("user32.dll", ExactSpelling = true, CharSet = CharSet.Unicode)]
    private static extern uint RegisterWindowMessageW(string message);

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool RegisterHotKey(nint window, int id, uint modifiers, uint key);

    [DllImport("user32.dll", ExactSpelling = true)]
    [return: MarshalAs(UnmanagedType.Bool)]
    private static extern bool UnregisterHotKey(nint window, int id);
}
