namespace GridDesk;

internal static partial class Native
{
    internal static bool IsTop(nint h) => (GetLong(h, -20) & 8) != 0;
    internal static bool Stack(nint h, nint after) => SetWindowPos(h, after, 0, 0, 0, 0, 0x213);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] internal static extern nint FindWindowExW(nint parent, nint prev, string cls, string? name);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] internal static extern nint FindWindowW(string cls, string? name);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(nint h, System.Text.StringBuilder b, int size);
    [DllImport("user32.dll")] internal static extern nint GetTopWindow(nint parent);
    [DllImport("user32.dll")] internal static extern nint GetAncestor(nint h, int kind);
    [DllImport("user32.dll")] internal static extern uint GetWindowThreadProcessId(nint h, out uint pid);
    [DllImport("user32.dll")] internal static extern bool IsWindow(nint h);
    internal static string Class(nint h)
    {
        var b = new System.Text.StringBuilder(96);
        GetClassNameW(h, b, b.Capacity);
        return b.ToString();
    }
}

// Follow Explorer's raised desktop, without observing keys or activating any window.
internal sealed class DeskLayer : IDisposable
{
    delegate void Callback(nint hook, uint type, nint window, int obj, int child, uint thread, uint time);
    [DllImport("user32.dll")] static extern nint SetWinEventHook(uint lo, uint hi, nint dll, Callback fn, uint pid, uint tid, uint flags);
    [DllImport("user32.dll")] static extern bool UnhookWinEvent(nint hook);
    readonly Callback notify; readonly nint foreground, order;
    readonly List<Card> cards;
    readonly DispatcherTimer settle = new(DispatcherPriority.Input) { Interval = TimeSpan.FromMilliseconds(65) };
    readonly Dispatcher dispatcher = Dispatcher.CurrentDispatcher;
    bool disposed, queued, raised; int remaining;
    readonly HashSet<nint> surfaced = [];
    static nint Cached;
    internal static nint DesktopRoot()
    {
        nint shell = Native.GetShellWindow();
        if (shell == 0)
            return 0;
        if (Cached != 0 && Native.IsWindow(Cached) && Native.FindWindowExW(Cached, 0, "SHELLDLL_DefView", null) != 0)
            return Cached;
        if (Native.FindWindowExW(shell, 0, "SHELLDLL_DefView", null) != 0)
            return Cached = shell;
        nint next = 0;
        for (int i = 0; i < 64; i++)
        {
            next = Native.FindWindowExW(0, next, "WorkerW", null);
            if (next == 0)
                break;
            if (Native.FindWindowExW(next, 0, "SHELLDLL_DefView", null) != 0)
                return Cached = next;
        }
        return shell;
    }
    internal static bool DeskFocus(nint fg, nint desk) => fg != 0 && (fg == desk || fg == Native.GetShellWindow() || Native.GetAncestor(fg, 2) == desk);
    internal static Dictionary<nint, int> Order()
    {
        var order = new Dictionary<nint, int>();
        for (nint w = Native.GetTopWindow(0); w != 0 && order.Count < 4096 && order.TryAdd(w, order.Count); w = Native.GetWindow(w, 2))
        {
        }
        return order;
    }
    static void BehindApps(nint h, nint desk)
    {
        if (Native.IsTop(h))
            Native.Stack(h, -2);
        if (Native.IsTop(desk))
        {
            Native.Stack(h, 1);
            return;
        }
        var prev = Native.GetWindow(desk, 3);
        if (prev != h)
            Native.Stack(h, prev != 0 && !Native.IsTop(prev) ? prev : 0);
    }
    internal static void PlaceOne(nint h)
    {
        var desk = DesktopRoot();
        if (desk == 0)
            return;
        if (DeskFocus(Native.GetForegroundWindow(), desk) && Native.IsTop(desk))
            Native.Stack(h, -1);
        else
            BehindApps(h, desk);
    }
    public DeskLayer(List<Card> items)
    {
        cards = items;
        notify = Changed;
        foreground = SetWinEventHook(3, 3, 0, notify, 0, 0, 0);
        Native.GetWindowThreadProcessId(Native.GetShellWindow(), out var pid);
        if (pid != 0)
            order = SetWinEventHook(0x8004, 0x8004, 0, notify, pid, 0, 2);
        settle.Tick += (_, _) => { Sync(); if (--remaining <= 0) settle.Stop(); };
    }
    void Changed(nint hook, uint type, nint window, int obj, int child, uint tid, uint time)
    {
        if (disposed || cards.Count == 0 || queued)
            return;
        queued = true;
        dispatcher.BeginInvoke(DispatcherPriority.Input, new Action(() => { queued = false; if (disposed) return; Pulse(); }));
    }
    internal void Pulse()
    {
        if (disposed || cards.Count == 0)
            return;
        Sync();
        remaining = 8;
        settle.Start();
    }
    internal void Sync()
    {
        if (disposed || cards.Count == 0)
            return;
        var desk = DesktopRoot();
        if (desk == 0)
            return;
        var fg = Native.GetForegroundWindow();
        if (fg == 0)
            return;
        bool focus = DeskFocus(fg, desk);
        var stacking = Order();
        if (!stacking.TryGetValue(desk, out int zDesk))
            return;
        var hs = cards.Select(c => new WindowInteropHelper(c).Handle).Where(h => h != 0).ToArray();
        var ourSet = hs.ToHashSet();
        int zForeground = stacking.GetValueOrDefault(fg, -1);
        bool task = Native.Class(fg) is "Shell_TrayWnd" or "Shell_SecondaryTrayWnd" or "NotifyIconOverflowWindow" or "#32768";
        bool retreat = !focus && !task && !ourSet.Contains(fg) && raised;
        if (retreat)
        {
            raised = false;
            surfaced.Clear();
        }
        foreach (var h in hs)
        {
            if (!stacking.TryGetValue(h, out int z))
                continue;
            if (Native.IsIconic(h))
            {
                Native.ShowWindow(h, 4);
                PlaceOne(h);
                continue;
            }
            if (focus)
            {
                if (z > zDesk)
                {
                    raised = true;
                    var after = Native.IsTop(desk) || !surfaced.Add(h) ? -1 : 0;
                    Native.Stack(h, after);
                }
            }
            else if (!task && !ourSet.Contains(fg) && (retreat || Native.IsTop(h) || z > zDesk && !Native.IsTop(desk) || zForeground >= 0 && z < zForeground && zForeground < zDesk))
            {
                BehindApps(h, desk);
            }
        }
    }
    public void Dispose()
    {
        disposed = true;
        settle.Stop();
        if (foreground != 0)
            UnhookWinEvent(foreground);
        if (order != 0)
            UnhookWinEvent(order);
    }
}
