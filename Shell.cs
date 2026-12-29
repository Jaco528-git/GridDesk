global using System;
global using System.IO;
global using System.Linq;
global using System.Diagnostics;
global using System.Threading;
global using System.Threading.Tasks;
global using System.Collections.Generic;
global using System.Runtime.InteropServices;
global using System.Windows;
global using System.Windows.Interop;
global using System.Windows.Media;
global using System.Windows.Controls;
global using System.Windows.Threading;
global using System.Windows.Input;
global using System.Windows.Media.Imaging;
global using System.Text.Json;
global using Forms = System.Windows.Forms;

namespace GridDesk;

// Shell desktop view, scoped to this interactive Windows session. See ShObjIdl_core.h / ExDisp.h.
internal static class Desktop
{
    [ComImport, Guid("85CB6900-4D95-11CF-960C-0080C7F4EE85"), InterfaceType(ComInterfaceType.InterfaceIsDual)]
    interface WindowsList
    {
        void Count(); void Item(); void Enum(); void Register(); void Pending(); void Revoke(); void Navigate(); void Active();
        [return: MarshalAs(UnmanagedType.IDispatch)] object FindWindowSW(ref object loc, ref object root, int cls, out int hwnd, int opts);
    }
    [ComImport, Guid("6d5140c1-7436-11ce-8034-00aa006009fa"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Provider
    {
        void QueryService(ref Guid service, ref Guid iid, [MarshalAs(UnmanagedType.Interface)] out Browser b);
    }
    [ComImport, Guid("000214E2-0000-0000-C000-000000000046"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface Browser
    {
        void Window(); void Help(); void Insert(); void Menu(); void Remove(); void Status(); void Enable(); void Translate();
        void Browse(); void State(); void Control(); void Message();
        void QueryActiveShellView([MarshalAs(UnmanagedType.Interface)] out object view);
    }
    [ComImport, Guid("1af3a467-214f-4298-908e-06b03e0b39f9"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface View
    {
        void Current(); void Mode(); void Folder(); void Item(int index, out IntPtr pidl); void Count(uint flags, out int total); void Items(); void Marked(); void Focused();
        void Position(IntPtr pidl, out GridPoint point); void Spacing(); void DefaultSpacing(); void AutoArrange(); void Select(); void Move();
        void Group(); void GetGroup(); void SetProperty(); void GetProperty(); void Tiles(); void Extended(); void Text();
        void SetFlags(uint mask, uint value); void GetFlags(out uint flags);
    }
    [StructLayout(LayoutKind.Sequential)]
    struct GridPoint
    {
        public int X, Y;
    }
    static View Current()
    {

        var w = (WindowsList)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("9BA05972-F6A8-11CF-A442-00A0C90A8F39"), true)!)!;
        object loc = 0, root = 0;
        var win = w.FindWindowSW(ref loc, ref root, 8, out int h, 1);
        if (h == 0 || win == null)
            throw new InvalidOperationException("无法访问 Windows 桌面");
        Guid svc = new("4C96BE40-915C-11CF-99D3-00AA004AE837"), iid = typeof(Browser).GUID;
        ((Provider)win).QueryService(ref svc, ref iid, out var b);
        b.QueryActiveShellView(out var raw);
        return (View)raw;
    }
    public static string LayoutDigest()
    {
        var view = Current();
        view.Count(2, out int total);
        var all = new List<string>();
        for (int k = 0; k < total; k++)
        {
            view.Item(k, out var ptr);
            try
            {
                view.Position(ptr, out var xy);
                all.Add(xy.X + "," + xy.Y);
            }
            finally { Marshal.FreeCoTaskMem(ptr); }
        }
        return string.Join(";", all.Order());
    }
    public static bool Hidden(bool? change = null)
    {
        var view = Current();
        const uint flag = 0x1000;
        view.GetFlags(out uint before);
        if (change.HasValue && ((before & flag) != 0) != change)
            view.SetFlags(flag, change.Value ? flag : 0);
        view.GetFlags(out uint after);
        return (after & flag) != 0;
    }
    static readonly int Session = Process.GetCurrentProcess().SessionId;
    public static bool Conflict()
    {
        foreach (string n in new[] { "pecofence", "LumaDock", "Fences", "DesktopCards" })
        {
            var group = Process.GetProcessesByName(n);
            try
            {
                if (group.Any(p => p.SessionId == Session))
                    return true;
            }
            finally { foreach (var p in group) p.Dispose(); }
        }
        return false;
    }

    public static readonly string Base = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData), "GridDesk");
    static readonly string Journal = Path.Combine(Base, "session.json");
    public static readonly string Key = @"Local\GridDesk." + Process.GetCurrentProcess().SessionId;
    record Lease(int Pid, long Started, bool WasHidden, string Id, bool Active, string OriginalCells = "");
    public static bool Pending
    {
        get
        {
            try
            {
                return Read()?.Active == true;
            }
            catch { return true; }
        }
    }
    static Lease? Read() => File.Exists(Journal) ? JsonSerializer.Deserialize<Lease>(File.ReadAllText(Journal)) : null;
    static void Write(Lease l)
    {
        Directory.CreateDirectory(Base);
        string temp = Journal + ".tmp";
        using (var s = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
        {
            JsonSerializer.Serialize(s, l);
            s.Flush(true);
        }
        File.Move(temp, Journal, true);
    }
    public static bool Restore(string? id = null)
    {
        var l = Read();
        if (l == null || !l.Active || id != null && id != l.Id)
            return true;
        if (Hidden(l.WasHidden) != l.WasHidden)
            return false;
        Write(l with
        {
            Active = false
        });
        return true;
    }
    public static void Enter()
    {
        if (Conflict())
            throw new Exception("请先正常退出 LumaDock 或 PecoFence。");
        if (Read()?.Active == true && !Restore())
            throw new Exception("上次桌面状态仍待恢复");
        using var self = Process.GetCurrentProcess();
        var id = Guid.NewGuid().ToString("N");
        var l = new Lease(self.Id, self.StartTime.ToUniversalTime().Ticks, Hidden(), id, true, LayoutDigest());
        using var ready = new EventWaitHandle(false, EventResetMode.ManualReset, Key + id);
        Write(l);
        try
        {
            using var guard = Process.Start(new ProcessStartInfo(Path.Combine(AppContext.BaseDirectory, "GridDesk.exe"), "--guard " + id) { UseShellExecute = false, WorkingDirectory = AppContext.BaseDirectory });
            if (!ready.WaitOne(5000) || guard == null || guard.HasExited)
                throw new Exception("恢复助手未就绪");
            if (!Hidden(true))
                throw new Exception("本系统无法可靠切换桌面图标");
        }
        catch { Restore(id); throw; }
    }
    public static int Guard(string id)
    {
        var l = Read();
        if (l == null || l.Id != id || !l.Active)
            return 2;
        try
        {
            using var p = Process.GetProcessById(l.Pid);
            if (p.StartTime.ToUniversalTime().Ticks != l.Started)
                return 3;
            using var signal = EventWaitHandle.OpenExisting(Key + id);
            signal.Set();
            p.WaitForExit();
        }
        catch (ArgumentException) { }
        for (int i = 0; i < 20; i++)
        {
            try
            {
                if (Restore(id))
                    return 0;
            }
            catch { }
            Thread.Sleep(500);
        }
        return 4;
    }
    public static void Log(string text)
    {
        try
        {
            Directory.CreateDirectory(Base);
            File.AppendAllText(Path.Combine(Base, "events.log"), DateTime.Now.ToString("s") + " " + text + Environment.NewLine);
        }
        catch { }
    }
}
static partial class Native
{
    [DllImport("user32.dll")] internal static extern IntPtr GetShellWindow();
    [DllImport("user32.dll")] internal static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] internal static extern IntPtr GetWindow(IntPtr h, uint cmd);
    [DllImport("user32.dll")] internal static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] internal static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] internal static extern bool ShowWindow(IntPtr h, int cmd);
    [DllImport("user32.dll")] static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern int GetLong(IntPtr h, int n);
    [DllImport("user32.dll", EntryPoint = "SetWindowLongW")] static extern int SetLong(IntPtr h, int n, int val);
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr h, int flag, ref int value, int size);
    [DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr h, ref Margins m);
    [StructLayout(LayoutKind.Sequential)]
    struct Margins
    {
        public int l, r, t, b;
    }
    public static void Lower(IntPtr h)
    {
        var shell = GetShellWindow();
        if (shell == 0)
            return;
        var prev = GetWindow(shell, 3); // GW_HWNDPREV
        if (prev != 0 && prev != h)
            SetWindowPos(h, prev, 0, 0, 0, 0, 0x13);
    }
    public static bool Attach(Window win, bool glass, bool keyboard = false)
    {
        var h = new WindowInteropHelper(win).Handle;
        SetLong(h, -20, (GetLong(h, -20) | (keyboard ? 0x80 : 0x08000080)) & ~0x40000);
        Lower(h);
        if (!glass)
            return false;
        int dark = 1, corner = 2, backdrop = 3;
        Margins m = new()
        {
            l = -1
        };
        DwmSetWindowAttribute(h, 20, ref dark, 4);
        DwmSetWindowAttribute(h, 33, ref corner, 4);
        if (DwmExtendFrameIntoClientArea(h, ref m) != 0 || DwmSetWindowAttribute(h, 38, ref backdrop, 4) != 0)
            return false;
        HwndSource.FromHwnd(h).CompositionTarget.BackgroundColor = Colors.Transparent;
        return true;
    }
}
