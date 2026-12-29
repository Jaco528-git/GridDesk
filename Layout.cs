namespace GridDesk;

// Cards use half steps of the widget grid. A 3x2 widget spans 6x4 small
// cells. Both systems share the same origin and 14-DIP gutters.
internal readonly record struct CardGrid(double X, double Y, double Dx, double Dy, int Columns, int Rows, int Gap)
{
    public static CardGrid For(Rect area, IReadOnlyList<Docked> docks, int divisions)
    {
        var slot = docks.FirstOrDefault(d => d.Cell != null && d.Slot.HasValue);
        double pitchX = 135, pitchY = 156;
        if (slot != null)
        {
            var span = WidgetWindows.Span(slot.Window);
            pitchX = (slot.Occupied.Width + 14) / span.Cols;
            pitchY = (slot.Occupied.Height + 14) / span.Rows;
        }
        int gap = divisions == 2 ? 14 : 8;
        (double start, double step, int n) Axis(double start, double length, double pitch)
        {
            double step = pitch / divisions;
            int big = (int)Math.Floor((length + 14) / pitch);
            var origin = start + (length - big * pitch + 14) / 2;
            origin -= Math.Floor((origin - start + .0001) / step) * step;
            return (origin, step, (int)Math.Floor((start + length - origin + gap + .0001) / step));
        }
        var x = Axis(area.Left, area.Width, pitchX);
        var y = Axis(area.Top, area.Height, pitchY);
        return new(x.start, y.start, x.step, y.step, x.n, y.n, gap);
    }
    public Rect Cell(int col, int row, int w, int h) => new(X + col * Dx, Y + row * Dy, w * Dx - Gap, h * Dy - Gap);
    public bool Contains(Rect b)
    {
        bool Integral(double n) => Math.Abs(n - Math.Round(n)) < .0001;
        return Integral((b.X - X) / Dx) && Integral((b.Y - Y) / Dy) && Integral((b.Width + Gap) / Dx) && Integral((b.Height + Gap) / Dy)
         && b.X >= X - .001 && b.Y >= Y - .001 && b.Right <= X + Columns * Dx - Gap + .001 && b.Bottom <= Y + Rows * Dy - Gap + .001;
    }
}

internal static class LayoutEngine
{
    const string Weather = "@weather";
    internal const int Chrome = 54;
    static readonly HashSet<string> Side = ["游戏平台", "游戏插件", "游戏", "影音娱乐", "系统工具", "图片", "其他文件", "辅助组件", "安装包", "压缩包"];
    public static List<Box> Plan(Config c, Entry[] entries, Rect work) => Plan(c, entries, new ScreenMap(work, null), []);
    public static List<Box> Plan(Config c, Entry[] entries, ScreenMap screen, IReadOnlyList<Docked> docks)
    {
        var scene = c.S;
        bool useSide = scene.Dual && screen.Other.HasValue;
        var pins = scene.Pins(screen.Profile);
        var groups = c.DesktopGroups(entries).Select(g => (Title: g.Key, Entries: g.ToArray())).ToList();
        var sections = groups.Where(g => scene.Nested(g.Title) && g.Entries.All(e => !e.IsFile))
         .ToDictionary(g => g.Title, g => NestedGrid.SectionsOf(c, g.Entries));
        int pending = c.Inbox(entries);
        if (pending > 0 && c.Current == "日常" && !scene.Muted.Contains("@inbox"))
            groups.Insert(0, ("@inbox", Array.Empty<Entry>()));
        if (scene.Weather)
            groups.Insert(0, (Weather, Array.Empty<Entry>()));
        // On a very small work area, temporarily combine sibling cards instead of dropping entries.
        var built = Fit(groups);
        if (built != null)
            return built;
        var families = groups.GroupBy(x => Sections.Parent(x.Title)).Where(g => g.Count() > 1)
         .OrderBy(g => g.Key == "AI 助手" ? 2 : g.Key == "日常办公" ? 1 : 0).ThenByDescending(g => g.Count()).ToList();
        foreach (var family in families)
        {
            if (family.Any(x => pins.GetValueOrDefault(x.Title)?.Locked == true))
                continue;
            groups.RemoveAll(x => Sections.Parent(x.Title) == family.Key);
            groups.Add((family.Key, family.SelectMany(x => x.Entries).ToArray()));
            built = Fit(groups);
            if (built != null)
                return built;
        }
        throw new InvalidOperationException("工作区无法容纳全部卡片和挂件。已保留选择，请调整固定位置、图标大小或分组。");
        List<Box>? Fit(List<(string Title, Entry[] Entries)> groups)
        {
            var anchors = groups.Where(g => !pins.ContainsKey(g.Title) && Sections.Parent(g.Title) != g.Title)
             .GroupBy(g => Sections.Parent(g.Title)).ToDictionary(g => g.Key, g => g.OrderByDescending(x => x.Entries.Length).First().Title);
            Pin Get(string k)
            {
                if (pins.TryGetValue(k, out var own))
                    return own;
                var parent = Sections.Parent(k);
                if (parent == k || !pins.TryGetValue(parent, out var old))
                    return new Pin();
                return anchors.GetValueOrDefault(parent) == k ? old with
                {
                    Locked = false,
                    Rank = 0
                } : new Pin(old.Screen);
            }
            // Anchor existing corner and edge groups before fitting nearby interior
            // groups. Otherwise rounding a wide card can move an entire column.
            int EdgeCount(Pin p) => p.X < 0 || p.Y < 0 ? 0 :
             (p.X < .02 || p.X > .98 ? 1 : 0) + (p.Y < .02 || p.Y > .98 ? 1 : 0);
            var ordered = groups.OrderByDescending(g => Get(g.Title).Locked)
             .ThenByDescending(g => Get(g.Title).Rank)
             .ThenByDescending(g => pins.ContainsKey(g.Title))
             .ThenByDescending(g => Get(g.Title).X >= 0)
             .ThenByDescending(g => EdgeCount(Get(g.Title)))
             .ThenByDescending(g => g.Title == Weather)
             .ThenByDescending(g => Get(g.Title).Screen != "自动")
             .ThenByDescending(g => g.Title == "安装包")
             .ThenByDescending(g => g.Entries.Length > 2 ? g.Entries.Length : 0)
             .ThenBy(g => Math.Min(Get(g.Title).X, 1 - Get(g.Title).X)).ToList();
            // Prefer full grids before reducing icon size. Subdivide further only on
            // crowded screens. Scrolling remains available even in the smallest layout.
            foreach (var (size, div, limit) in new[]{(c.Size,2,7),(Math.Min(c.Size,42),2,6),(Math.Min(c.Size,36),2,4),
          (Math.Min(c.Size,34),4,3),(30,4,2),(28,4,1),(28,6,1),(28,8,1)})
            {
                var grids = new[] { CardGrid.For(screen.Safe(false), docks, div), CardGrid.For(screen.Safe(true), docks, div) };
                var taken = docks.Select(z => z.Occupied).Where(z => !z.IsEmpty).ToList();
                List<Box> result = [];
                bool ok = true;
                foreach (var g in ordered)
                {
                    var pin = Get(g.Title);
                    if (div >= 8 && !pin.Locked)
                        pin = new Pin();
                    bool inbox = g.Title == "@inbox", strip = g.Title == Weather || inbox;
                    bool download = g.Title.StartsWith("下载 · ") || g.Title == "安装包";
                    var mode = scene.CardSizes.GetValueOrDefault(g.Title, "自动");
                    bool slim = mode == "单行" || download && mode == "自动";
                    bool external = useSide && (pin.Screen == "副屏" || pin.Screen == "自动" && (Side.Contains(Sections.Parent(g.Title)) || download || inbox));
                    bool right = inbox ? false : strip ? scene.DockMode != "主屏左侧" : scene.Layout == "右侧" || scene.Layout == "双侧" && g.Entries.All(e => e.IsFile);
                    bool bottom = scene.Layout == "底部" && !strip;
                    Box? best = null;
                    foreach (bool side in useSide && (pin.Screen == "自动" || !pins.ContainsKey(g.Title)) ? new[] { external, !external } : new[] { external })
                    {
                        var grid = grids[side ? 1 : 0];
                        if (grid.Columns <= 0 || grid.Rows <= 0)
                            continue;
                        var count = g.Entries.Length;
                        int cols = Math.Clamp(count, 1, limit == 1 || mode == "窄卡" ? 2 : download && mode == "自动" ? 3 : 4);
                        NestedGrid? inner = null;
                        if (div < 8 && sections.TryGetValue(g.Title, out var slices) && slices.Length > 0)
                        {
                            cols = limit == 1 || mode == "窄卡" || count <= 2 ? 2 : 4;
                            inner = NestedGrid.Build(slices, cols, size);
                        }
                        int needed = (count + cols - 1) / cols;
                        double idealWidth = strip ? 310 : Math.Max(div == 2 ? 156 : 146, cols * (size + (div == 2 ? 24 : 18)) + 24);
                        if (div >= 8 && !strip)
                            idealWidth = 140;
                        int width = (int)Math.Ceiling((idealWidth + grid.Gap) / grid.Dx);
                        if (div == 2)
                        {
                            // Two small cards plus their gutter have the width of a wide card.
                            // Three icons can also use one widget-width column.
                            int pair = Math.Max(3, (int)Math.Ceiling((2 * (size + 24) + 24 + grid.Gap) / grid.Dx));
                            width = strip || cols == 4 ? 2 * pair : cols <= 2 ? pair : width;
                        }
                        if (inbox)
                            width = (int)Math.Ceiling((218 + grid.Gap) / grid.Dx);
                        int cap = g.Title == "安装包" && mode == "自动" ? Math.Min(2, limit) : slim ? 1 : mode is "紧凑" or "窄卡" ? Math.Min(2, limit) : limit;
                        var content = inner?.HeightFor(cap) ?? Math.Min(cap, needed) * Height(size, g.Entries, g.Title);
                        int height = (int)Math.Ceiling(((strip ? 56 : Chrome + content) + grid.Gap) / grid.Dy);
                        if (width > grid.Columns)
                            continue;
                        height = Math.Min(height, grid.Rows);
                        var dim = grid.Cell(0, 0, width, height);
                        if (!strip && dim.Height < Chrome + Height(size, g.Entries, g.Title))
                            continue;
                        bool manual = pin.X >= 0 && pin.Y >= 0 && side == external;
                        var area = screen.Safe(side);
                        double wantX = manual ? area.Left + Math.Clamp(pin.X, 0, 1) * (area.Width - dim.Width) : right ? area.Right - dim.Width : area.Left;
                        double wantY = manual ? area.Top + Math.Clamp(pin.Y, 0, 1) * (area.Height - dim.Height) : bottom ? area.Bottom - dim.Height : area.Top;
                        var parent = Sections.Parent(g.Title);
                        if (!manual && parent != g.Title && !pins.ContainsKey(g.Title))
                        {
                            var relative = result.FirstOrDefault(b => Sections.Parent(b.Title) == parent && area.Contains(b.Bounds));
                            if (relative != null)
                            {
                                wantX = relative.Bounds.Left;
                                wantY = relative.Bounds.Top;
                                manual = true;
                            }
                        }
                        double score = double.MaxValue;
                        for (int row = 0; row <= grid.Rows - height; row++)
                        for (int col = 0; col <= grid.Columns - width; col++)
                        {
                            var r = grid.Cell(col, row, width, height);
                            double dx = Math.Abs(r.Left - wantX), dy = Math.Abs(r.Top - wantY);
                            double cost = manual ? dx * dx + dy * dy : bottom ? dy * 8 + dx : dx * 2.4 + dy;
                            if (cost >= score)
                                continue;
                            bool free = true;
                            foreach (var z in taken)
                            if (Rect.Inflate(z, grid.Gap - .02, grid.Gap - .02).IntersectsWith(r))
                            {
                                free = false;
                                break;
                            }
                            if (!free)
                                continue;
                            best = new(g.Title, g.Entries, size, cols, r, div, inbox ? pending : 0, inner);
                            score = cost;
                        }
                        if (best != null)
                            break;
                    }
                    if (best == null)
                    {
                        ok = false;
                        break;
                    }
                    result.Add(best);
                    taken.Add(best.Bounds);
                }
                if (ok)
                    return result;
            }
            return null;
        }
    }
    public static int Height(int size, Entry[] items, string title = "") => size + (title != "常用入口" && items.Any(e => e.IsFile) ? 38 : 25);
    public static Pin Position(ScreenMap map, Rect current, bool locked = false)
    {
        bool side = map.IsOther(current);
        var a = map.Safe(side);
        return new(side ? "副屏" : "主屏", Math.Clamp((current.Left - a.Left) / Math.Max(1, a.Width - current.Width), 0, 1), Math.Clamp((current.Top - a.Top) / Math.Max(1, a.Height - current.Height), 0, 1), locked);
    }
    public static void Drop(Scene scene, ScreenMap map, string title, Rect rect)
    {
        if (map.IsOther(rect))
            scene.Dual = true;
        var pins = scene.Pins(map.Profile);
        long rank = pins.Values.Select(p => p.Rank).DefaultIfEmpty().Max() + 1;
        pins[title] = Position(map, rect) with
        {
            Rank = rank
        };
    }
}
