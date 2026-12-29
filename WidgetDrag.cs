namespace GridDesk;

// The native drag loop can publish its final rectangle well after button-up.
// Use the rectangle itself as the signal. Mouse state only defers the commit.
internal sealed class WidgetDrag : IDisposable
{
    readonly DispatcherTimer poll = new(DispatcherPriority.Background) { Interval = TimeSpan.FromMilliseconds(85) };
    readonly Action<ScreenMap, Widget[]> released;
    readonly Dictionary<string, Widget> baseline = [];
    readonly Dictionary<nint, Rect> observed = [];
    Widget[] watched = [];
    ScreenMap? screen;
    int stable;
    public WidgetDrag(Action<ScreenMap, Widget[]> handler)
    {
        released = handler;
        poll.Tick += (_, _) => Tick(WidgetWindows.Dragging);
    }
    public bool Busy => stable > 0 || WidgetWindows.Dragging;
    public void Watch(ScreenMap map, Widget[] current)
    {
        poll.Stop();
        stable = 0;
        observed.Clear();
        if (map.Disconnected)
        {
            Stop();
            return;
        }
        if (map != screen)
            baseline.Clear();
        screen = map;
        watched = current.GroupBy(w => w.Kind).Where(g => g.Count() == 1).Select(g => g.First()).ToArray();
        foreach (var w in watched)
        {
            baseline[w.Kind] = w;
            observed[w.Handle] = w.Area;
        }
        if (watched.Length > 0)
            poll.Start();
    }
    public void Stop()
    {
        poll.Stop();
        watched = [];
        screen = null;
        baseline.Clear();
        observed.Clear();
        stable = 0;
    }
    // Also used before a file refresh or health check can reapply stale slots.
    internal Widget[] Moved(ScreenMap map, Widget[] current)
    {
        if (map != screen || map.Disconnected)
            return [];
        return current.GroupBy(w => w.Kind).Where(g => g.Count() == 1).Select(g => g.First())
         .Where(w => baseline.TryGetValue(w.Kind, out var old) && old.Pid == w.Pid && HasMoved(old.Area, w.Area) &&
             (map.Primary.IntersectsWith(w.Area) || map.Other?.IntersectsWith(w.Area) == true)).ToArray();
    }
    internal void Tick(bool down)
    {
        if (screen == null || down)
        {
            stable = 0;
            return;
        }
        bool changed = false;
        foreach (var w in watched)
        {
            var r = WidgetWindows.Area(w.Handle);
            if (r.IsEmpty)
                continue;
            if (observed[w.Handle] != r)
            {
                observed[w.Handle] = r;
                changed = true;
            }
        }
        if (changed)
        {
            stable = 1;
            return;
        }
        if (stable == 0 || ++stable < 3)
            return;
        stable = 0;
        var moved = watched.Where(w => HasMoved(w.Area, observed[w.Handle])).ToArray();
        if (moved.Length > 0)
            released(screen, moved);
    }
    internal static bool HasMoved(Rect before, Rect after) => !before.IsEmpty && !after.IsEmpty &&
      (Math.Abs(before.Left - after.Left) > 1 || Math.Abs(before.Top - after.Top) > 1);
    public void Dispose() => Stop();
}
