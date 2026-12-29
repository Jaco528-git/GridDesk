using System.Text;
using System.Globalization;
namespace GridDesk;

internal record Widget(string Kind, nint Handle, int Pid, string Class, Rect Area, nint Parent, long Style, long Ex, bool Visible, bool Min);
internal static partial class WidgetWindows
{
    internal const string Dida = "滴答清单", Meter = "额度浮窗";
    delegate bool Visit(nint window, nint arg);
    [StructLayout(LayoutKind.Sequential)]
    struct Bounds
    {
        public int l, t, r, b;
    }
    [DllImport("user32.dll")] static extern bool EnumWindows(Visit cb, nint arg);
    [DllImport("user32.dll")] static extern bool EnumChildWindows(nint parent, Visit cb, nint arg);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(nint h, out int pid);
    [DllImport("user32.dll")] static extern bool GetWindowRect(nint h, out Bounds rect);
    [DllImport("user32.dll")] static extern nint GetParent(nint h);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(nint h, StringBuilder s, int max);
    [DllImport("user32.dll", EntryPoint = "GetWindowLongW")] static extern uint GetLong(nint h, int n);
    [DllImport("user32.dll")] static extern nint SetThreadDpiAwarenessContext(nint value);
    [DllImport("user32.dll")] static extern uint GetDpiForSystem();
    internal static double Scale => Math.Max(1, (GetDpiForMonitor(MonitorFromPoint(new(0, 0), 1), 0, out var px, out _) == 0 && px > 0 ? px : GetDpiForSystem()) / 96d);
    internal static Rect Area(nint h)
    {
        if (!GetWindowRect(h, out var r) || r.r <= r.l || r.b <= r.t)
            return Rect.Empty;
        double s = Scale;
        return new Rect(r.l / s, r.t / s, (r.r - r.l) / s, (r.b - r.t) / s);
    }
    static string Class(nint h)
    {
        var sb = new StringBuilder(180);
        GetClassNameW(h, sb, 180);
        return sb.ToString();
    }
    internal static List<Widget> Inspect(bool all = false)
    {
        var list = new List<Widget>();
        var ids = new Dictionary<int, string>();
        foreach (var name in new[] { "TickTick", "cockpit-tools" })
        foreach (var p in Process.GetProcessesByName(name))
        {
            using (p)
                ids[p.Id] = name == "TickTick" ? Dida : Meter;
        }
        if (ids.Count == 0)
            return list;
        bool Add(nint h, nint _)
        {
            GetWindowThreadProcessId(h, out int pid);
            if (!ids.TryGetValue(pid, out string? kind))
                return true;
            Rect r = Area(h);
            if (r.IsEmpty || r.Width < 70 || r.Height < 60)
                return true;
            var visible = Native.IsWindowVisible(h);
            if (!all && !visible)
                return true;
            list.Add(new(kind, h, pid, Class(h), r, GetParent(h), GetLong(h, -16), GetLong(h, -20), visible, Native.IsIconic(h)));
            return true;
        }
        EnumWindows((h, _) => { Add(h, 0); if (all && (Class(h) is "Progman" or "WorkerW")) EnumChildWindows(h, Add, 0); return true; }, 0);
        return list;
    }
}
