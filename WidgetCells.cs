namespace GridDesk;

internal static partial class WidgetWindows
{
    // A cell uses the same pitch on both monitors. Reserve a rectangle for the
    // launcher without resizing either third-party window. Coordinates are DIPs.
    const int Gutter = 14;
    internal static (int Rows, int Cols) Span(Widget w) => (w.Kind == Dida ? 6 : 3, 2);
    internal static string CellKey(ScreenMap m, string kind) => m.Profile + "/" + kind;
    static IEnumerable<Docked> Options(ScreenMap map, Scene scene, Widget w, bool dropped, int stepX, int stepY)
    {
        var saved = scene.WidgetCells.GetValueOrDefault(CellKey(map, w.Kind));
        bool other = map.Other.HasValue && (dropped ? map.IsOther(w.Area) : saved?.Other ??
          (scene.DockMode == "副屏" || scene.DockMode == "左屏优先" && map.Other.Value.Left < map.Primary.Left));
        var area = map.Safe(other);
        var (high, wide) = Span(w);
        int columns = (int)((area.Width + Gutter) / stepX), rows = (int)((area.Height + Gutter) / stepY);
        if (columns < wide || rows < high)
            yield break;
        double left = area.Left + (area.Width - columns * stepX + Gutter) / 2;
        double top = area.Top + (area.Height - rows * stepY + Gutter) / 2;
        bool manual = dropped || saved != null;
        double x = dropped ? (w.Area.Left - left) / stepX : saved?.Column ?? (scene.DockMode == "主屏左侧" ? 0 : columns - wide);
        double y = dropped ? (w.Area.Top - top) / stepY : saved?.Row ?? 0;
        var choices = from row in Enumerable.Range(0, rows - high + 1)
                      from col in Enumerable.Range(0, columns - wide + 1)
                      let dx = (x - col) * stepX
                      let dy = (y - row) * stepY
                      orderby manual ? dx * dx + dy * dy : row * 100000 + Math.Abs(dx)
                      select new WidgetCell(other, col, row);
        // Let both widgets keep a free position, snapping only near a grid line.
        if (dropped || saved is { X: not null, Y: not null })
        {
            double width = wide * stepX - Gutter, height = high * stepY - Gutter;
            var near = choices.First();
            bool meter = w.Kind == Meter;
            // Keep 1.7 list coordinates compatible. For the collapsible meter store
            // the anchor relative to the screen, independent of its current height.
            var bounds = meter ? map.Work(other) : area;
            double dx = meter ? bounds.Width : bounds.Width - width, dy = meter ? bounds.Height : bounds.Height - height;
            double Align(double pos, double grid) => Math.Abs(pos - grid) <= 8 ? grid : pos;
            double px = dropped ? Align(w.Area.Left, left + near.Column * stepX) : bounds.Left + saved!.X!.Value * dx;
            double py = dropped ? Align(w.Area.Top, top + near.Row * stepY) : bounds.Top + saved!.Y!.Value * dy;
            px = Math.Clamp(px, bounds.Left, bounds.Right - (meter ? w.Area.Width : width));
            py = Math.Clamp(py, bounds.Top, bounds.Bottom - (meter ? w.Area.Height : height));
            var free = near with
            {
                X = dx > 0 ? (px - bounds.Left) / dx : 0,
                Y = dy > 0 ? (py - bounds.Top) / dy : 0
            };
            // Near bottom/right, extend the reserved footprint inward instead of
            // forcing the short native window away from the user's drop point.
            var reserved = new Rect(Math.Min(px, bounds.Right - width), Math.Min(py, bounds.Bottom - height), width, height);
            yield return new(w, new Rect(new Point(px, py), w.Area.Size), true, free, reserved);
        }
        foreach (var cell in choices)
        {
            var slot = new Rect(left + cell.Column * stepX, top + cell.Row * stepY, wide * stepX - Gutter, high * stepY - Gutter);
            yield return new Docked(w, new Rect(slot.TopLeft, w.Area.Size), true, cell, slot);
        }
    }
    public static List<Docked> Plan(ScreenMap map, Scene scene, IEnumerable<Widget> input, nint drop = 0)
    {
        var all = input.ToArray();
        var actual = all.Where(w => w.Handle != 0).Select(w => new Docked(w, w.Area, false)).ToList();
        if (map.Disconnected || scene.DockMode == "仅避让" || all.Length == 0)
            return actual;
        // Different DPI or a user resize changes the shared cell pitch, never the
        // number of cells. Position changes alone cannot affect this calculation.
        var unique = all.GroupBy(w => w.Kind).Where(g => g.Count() == 1).Select(g => g.First()).ToArray();
        if (unique.Length == 0)
            return actual;
        int stepX = Math.Max(135, (int)Math.Ceiling(unique.Max(w => (w.Area.Width + Gutter) / Span(w).Cols)));
        int stepY = Math.Max(156, (int)Math.Ceiling(unique.Max(w => (w.Area.Height + Gutter) / Span(w).Rows)));
        var choices = unique
         .OrderByDescending(w => drop != 0 && w.Handle == drop)
         .ThenByDescending(w => scene.WidgetCells.ContainsKey(CellKey(map, w.Kind)))
         .ThenByDescending(w => w.Kind == Dida)
         .Select(w => Options(map, scene, w, drop != 0 && w.Handle == drop, stepX, stepY).ToArray()).Where(x => x.Length > 0).ToList();
        var result = actual.Where(t => !choices.Any(a => a[0].Window == t.Window)).ToList();
        // Try the nearest cell first. Backtrack if the taller widget cannot fit.
        bool Fit(int i)
        {
            if (i == choices.Count)
                return true;
            foreach (var candidate in choices[i])
            {
                if (result.Any(z => Rect.Inflate(z.Occupied, Gutter - .01, Gutter - .01).IntersectsWith(candidate.Occupied)))
                    continue;
                result.Add(candidate);
                if (Fit(i + 1))
                    return true;
                result.RemoveAt(result.Count - 1);
            }
            return false;
        }
        return Fit(0) ? result : actual;
    }
    internal static void UpgradeMeter(Config cfg, ScreenMap map, Widget[] running)
    {
        if (cfg.WidgetGridVersion >= 2 || map.Disconnected)
            return;
        cfg.WidgetGridVersion = 2;
        var meters = running.Where(w => w.Kind == Meter && w.Handle != 0).ToArray();
        var scene = cfg.S;
        string key = CellKey(map, Meter);
        if (meters.Length != 1 || scene.DockMode == "仅避让" || scene.WidgetCells.ContainsKey(key))
            return;
        var meter = meters[0];
        var area = map.Work(map.IsOther(meter.Area));
        if (!area.Contains(meter.Area))
            return;
        var slot = Plan(map, scene, running, meter.Handle).FirstOrDefault(s => s.Window == meter);
        if (slot?.Cell is not WidgetCell cell)
            return;
        // Preserve the current position exactly, even when it is near a grid line.
        scene.WidgetCells[key] = cell with
        {
            X = (meter.Area.Left - area.Left) / area.Width,
            Y = (meter.Area.Top - area.Top) / area.Height
        };
    }
    internal static bool RememberDrop(ScreenMap map, Scene scene, Widget[] input, nint handle)
    {
        if (handle == 0 || map.Disconnected || scene.DockMode == "仅避让")
            return false;
        var movedWidget = input.FirstOrDefault(w => w.Handle == handle);
        if (movedWidget == null || input.Count(w => w.Kind == movedWidget.Kind) != 1)
            return false;
        var trial = Config.Copy(scene);
        foreach (var p in Plan(map, scene, input))
        if (p.Cell != null)
            trial.WidgetCells[CellKey(map, p.Window.Kind)] = p.Cell;
        var slots = Plan(map, trial, input, handle);
        if (!slots.Any(x => x.Window.Handle == handle && x.Cell != null))
            return false;
        foreach (var z in slots)
        if (z.Cell != null && z.Window.Handle != 0)
            scene.WidgetCells[CellKey(map, z.Window.Kind)] = z.Cell;
        return true;
    }
}
