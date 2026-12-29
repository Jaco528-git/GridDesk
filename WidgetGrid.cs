namespace GridDesk;

// Bounds throughout are in primary-screen DIPs. Only same-scale screens join the canvas.
internal record ScreenMap(Rect Primary, Rect? Other)
{
    public bool Disconnected
    {
        get; init;
    }
    public string Profile => Other == null ? "single" : "dual";
    public Rect Work(bool second) => second && Other.HasValue ? Other.Value : Primary;
    public Rect Safe(bool second) => Rect.Inflate(Work(second), -18, -18);
    public bool IsOther(Rect r) => Other is Rect a && a.Contains(new Point(r.X + r.Width / 2, r.Y + r.Height / 2));
    public static ScreenMap Read()
    {
        double d = WidgetWindows.Scale;
        var main = Forms.Screen.PrimaryScreen;
        var primary = main?.WorkingArea is { Width: > 0, Height: > 0 } p ? new Rect(p.Left / d, p.Top / d, p.Width / d, p.Height / d) : SystemParameters.WorkArea;
        Rect? second = null;
        foreach (var screen in Forms.Screen.AllScreens.Where(s => !s.Primary).OrderBy(s => s.Bounds.Left))
        {
            var r = screen.WorkingArea;
            if (r.Width / d < 390 || r.Height / d < 390 || !WidgetWindows.MatchingScale(r.Left + 10, r.Top + 10))
                continue;
            second = new Rect(r.Left / d, r.Top / d, r.Width / d, r.Height / d);
            break;
        }
        return new(primary, second)
        {
            Disconnected = second == null && Forms.Screen.PrimaryScreen?.DeviceName == "WinDisc"
        };
    }
}
internal record Docked(Widget Window, Rect Target, bool Snap, WidgetCell? Cell = null, Rect? Slot = null)
{
    public Rect Occupied => Slot ?? Target;
}
internal static partial class WidgetWindows
{
    [DllImport("user32.dll")] static extern nint MonitorFromPoint(System.Drawing.Point point, uint flags);
    [DllImport("shcore.dll")] static extern int GetDpiForMonitor(nint monitor, int kind, out uint x, out uint y);
    [DllImport("user32.dll")] static extern bool SetWindowPos(nint hwnd, nint other, int x, int y, int cx, int cy, uint flags);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    [DllImport("dwmapi.dll")] static extern int DwmGetWindowAttribute(nint window, int param, out int value, int size);
    public static bool MatchingScale(int x, int y) => GetDpiForMonitor(MonitorFromPoint(new(x, y), 0), 0, out var px, out _) == 0 && Math.Abs(px / 96d - Scale) < .01;
    public static bool Dragging => (GetAsyncKeyState(1) & 0x8000) != 0;
    public static bool Candidate(Widget w)
    {
        var r = w.Area;
        if (w.Parent != 0 || !w.Visible || w.Min || r.IsEmpty || r.Width < 185 || r.Width > 540 || r.Height < 145 || r.Height > 1600)
            return false;
        // TickTick's main shell is a regular framed WPF window. Only the small tool widget is eligible.
        if (w.Kind == Dida)
            return w.Class.StartsWith("HwndWrapper[TickTick.exe;", StringComparison.OrdinalIgnoreCase) && (w.Ex & 0x80) != 0 && (w.Style & 0xC00000) == 0 && r.Height >= 260;
        // Both Cockpit windows use Tauri. The fixed-frame meter can collapse to 250×224.
        return w.Kind == Meter && w.Class == "Tauri Window" && (w.Style & 0x40000) == 0 && (w.Ex & 0x40000) != 0 && r.Width <= 405 && r.Height >= 185 && r.Height <= 680 && r.Height >= r.Width * .72;
    }
    public static Widget[] Current() => Inspect().Where(Candidate).Where(w => DwmGetWindowAttribute(w.Handle, 14, out int cloak, 4) != 0 || cloak == 0).OrderBy(w => w.Kind).ThenBy(w => w.Handle.ToInt64()).ToArray();
    public static Widget[] Reserve(Config c, IEnumerable<Widget> running, ScreenMap? map = null)
    {
        List<Widget> list = running.ToList();
        if (c.S.DockMode == "仅避让")
            return list.ToArray();
        // A temporarily disconnected monitor can leave oversized/off-screen native
        // windows. Don't replace the saved slot dimensions with those stale bounds.
        var screens = map ?? ScreenMap.Read();
        bool transient = screens.Disconnected || list.Any(w => w.Handle != 0 && !screens.Primary.IntersectsWith(w.Area) && screens.Other?.IntersectsWith(w.Area) != true);
        foreach (var name in new[] { Dida, Meter })
        {
            var subset = list.Where(w => w.Kind == name).ToArray();
            if (!transient && subset.Length == 1)
                c.WidgetSizes[name] = [subset[0].Area.Width, subset[0].Area.Height];
            if (subset.Length == 0 && c.WidgetSizes.TryGetValue(name, out var dims) && dims is { Length: 2 } && dims[0] >= 185 && dims[0] <= 540 && dims[1] >= 145 && dims[1] <= 1600)
                list.Add(new(name, 0, 0, "", new Rect(-10000, -10000, dims[0], dims[1]), 0, 0, 0, false, false));
        }
        return list.ToArray();
    }
    static bool Matches(Widget w)
    {
        GetWindowThreadProcessId(w.Handle, out int pid);
        return pid == w.Pid && Native.IsWindowVisible(w.Handle) && !Native.IsIconic(w.Handle) && Class(w.Handle) == w.Class &&
         Candidate(w with
         {
             Area = Area(w.Handle),
             Parent = GetParent(w.Handle),
             Style = GetLong(w.Handle, -16),
             Ex = GetLong(w.Handle, -20)
         });
    }
    static bool Move(Widget w, Rect target)
    {
        if (!Matches(w) || Dragging)
            return false;
        return SetWindowPos(w.Handle, IntPtr.Zero, (int)Math.Round(target.Left * Scale), (int)Math.Round(target.Top * Scale), 0, 0, 0x215);
    }
    public static bool Same(Rect a, Rect b) => !a.IsEmpty && !b.IsEmpty && Math.Abs(a.Left - b.Left) < 1 && Math.Abs(a.Top - b.Top) < 1 && Math.Abs(a.Width - b.Width) < 1 && Math.Abs(a.Height - b.Height) < 1;
    static readonly Dictionary<nint, (Widget Original, Rect Last)> moved = [];
    static readonly Dictionary<nint, Rect> refused = [];
    public static List<Docked> Place(List<Docked> slots)
    {
        List<Docked> result = [];
        foreach (var slot in slots)
        {
            Widget w = slot.Window;
            var to = slot.Target;
            if (w.Handle == 0)
            {
                result.Add(slot);
                continue;
            }
            if (slot.Snap && !Same(w.Area, to) && !Dragging && (!refused.TryGetValue(w.Handle, out var last) || !Same(last, to)))
            {
                bool wasMoved = Move(w, to);
                if (wasMoved)
                {
                    var original = moved.TryGetValue(w.Handle, out var prev) && prev.Original.Pid == w.Pid ? prev.Original : w;
                    moved[w.Handle] = (original, to);
                }
                if (!wasMoved || !Same(Area(w.Handle), to))
                    refused[w.Handle] = to;
            }
            var actual = Area(w.Handle);
            if (!actual.IsEmpty)
                result.Add(Same(actual, to) ? slot : slot with
                {
                    Target = actual,
                    Slot = null,
                    Cell = null,
                    Snap = false
                });
        }
        return result;
    }
    public static void AcceptDrag(Widget w)
    {
        // Do not restore the position from before the user moved the widget.
        moved.Remove(w.Handle);
        refused.Remove(w.Handle);
    }
    public static void Retry() => refused.Clear();
    public static void Restore()
    {
        var screens = ScreenMap.Read();
        foreach (var v in moved.Values)
        {
            var start = v.Original;
            if (!Matches(start) || !Same(Area(start.Handle), v.Last))
                continue;
            if (screens.Primary.Contains(start.Area) || screens.Other?.Contains(start.Area) == true)
                Move(start, start.Area);
        }
        moved.Clear();
        Retry();
    }
    public static string Fingerprint(ScreenMap m, IEnumerable<Widget> widgets) => m.ToString() + "|" + string.Join("|", widgets.Select(w => w.Handle + "-" + w.Area.ToString(System.Globalization.CultureInfo.InvariantCulture)));
}
