namespace GridDesk;

public record Entry(string Id, string Name, string Path, string Group, bool IsFile = false, bool Recommended = false, bool IsFolder = false, bool IsDownload = false, long Modified = 0)
{
    public string Ext => System.IO.Path.GetExtension(Path).ToLowerInvariant();
}
public record Pin(string Screen = "自动", double X = -1, double Y = -1, bool Locked = false, long Rank = 0);
public record WidgetCell(bool Other, int Column, int Row, double? X = null, double? Y = null);
public class Scene
{
    public HashSet<string> SplitGroups { get; set; } = ["AI 助手", "日常办公", "社交通讯", "影音娱乐", "系统工具"];
    public HashSet<string> SeparateGroups { get; set; } = [];
    public bool Nested(string category) => SplitGroups.Contains(category) && !SeparateGroups.Contains(category) && Sections.CanSplit(category);
    public string Presentation(string category) => Nested(category) ? "框内分组" : SplitGroups.Contains(category) ? "独立卡片" : "图标平铺";
    public void Present(string category, string mode)
    {
        if (mode == "图标平铺")
            SplitGroups.Remove(category);
        else
            SplitGroups.Add(category);
        if (mode == "独立卡片")
            SeparateGroups.Add(category);
        else
            SeparateGroups.Remove(category);
    }
    public Dictionary<string, string> CardSizes { get; set; } = [];
    public string DockMode { get; set; } = "仅避让";
    public Dictionary<string, WidgetCell> WidgetCells { get; set; } = [];
    public bool Dual { get; set; } = true;
    public Dictionary<string, Dictionary<string, Pin>> Placement { get; set; } = new();
    public Dictionary<string, Pin> Pins(string profile)
    {
        if (!Placement.TryGetValue(profile, out var values))
        {
            values = [];
            foreach (var pair in Positions)
                values[pair.Key] = new("主屏", pair.Value[0], pair.Value[1]);
            Placement[profile] = values;
        }
        return values;
    }
    public void ResetPins(string profile)
    {
        Positions.Clear();
        Placement[profile] = [];
    }

    public HashSet<string> On { get; set; } = [];
    public HashSet<string> Off { get; set; } = [];
    public HashSet<string> Muted { get; set; } = [];
    public Dictionary<string, double[]> Positions { get; set; } = [];
    public Dictionary<string, List<string>> Orders { get; set; } = [];
    public string FileRule { get; set; } = "指定";
    public bool Weather { get; set; } = true;
    public string Layout { get; set; } = "双侧";
    public string[] Defaults { get; set; } = [];
    public bool Show(Entry e)
    {
        if (Off.Contains(e.Id))
            return false;
        if (On.Contains(e.Id))
            return true;
        return e.IsFile && (FileRule == "全部" || FileRule == "文档" && e.Group == "文档" || FileRule == "仅文件夹" && e.IsFolder);
    }
    public void Set(Entry e, bool value)
    {
        if (value)
        {
            On.Add(e.Id);
            Off.Remove(e.Id);
        }
        else
        {
            On.Remove(e.Id);
            Off.Add(e.Id);
        }
    }
}
public class Config
{
    public bool IncludeDownloads { get; set; } = false;
    public int WidgetGridVersion { get; set; } = 1;
    public int Version { get; set; } = 1;
    public Dictionary<string, string> Subgroups { get; set; } = [];
    public HashSet<string> Expanded { get; set; } = [];
    public HashSet<string> FoldedSubs { get; set; } = [];
    public Dictionary<string, string> Badges { get; set; } = [];
    public string LoginScene { get; set; } = "日常";
    public bool Applied
    {
        get; set;
    }
    public Dictionary<string, double[]> WidgetSizes { get; set; } = [];
    public string Current { get; set; } = "日常";
    public Dictionary<string, Scene> Scenes { get; set; } = [];
    public Dictionary<string, string> Categories { get; set; } = [];
    public List<string> Added { get; set; } = [];
    public HashSet<string> Reviewed { get; set; } = [];
    public bool Glass
    {
        get; set;
    }
    public int Size { get; set; } = 50;
    public int Opacity { get; set; } = 62;
    public string City { get; set; } = "";
    public bool Online
    {
        get; set;
    }
    [System.Text.Json.Serialization.JsonIgnore] public Scene S => Scenes[Current];
    public string Category(Entry e) => Categories.GetValueOrDefault(e.Id, e.Group);
    public static readonly string[] Groups = ["文献与写作", "数据与编程", "地理与制图", "AI 助手", "日常办公", "社交通讯", "浏览器", "影音娱乐", "系统工具", "游戏平台", "游戏插件", "游戏", "其他应用", "常用入口", "文件夹", "文档", "图片", "压缩包", "其他文件", "辅助组件", "安装包", "待分类"];
    public static Config New(IEnumerable<Entry> apps)
    {
        Config c = new()
        {
            WidgetGridVersion = 2
        };
        c.Scenes["日常"] = new()
        {
            FileRule = "全部",
            Defaults = Groups[..5]
        };
        c.Scenes["娱乐"] = new()
        {
            Layout = "底部",
            Defaults = ["游戏平台", "游戏插件", "游戏", "影音娱乐", "社交通讯"]
        };
        foreach (var e in apps.Where(x => !x.IsFile && !x.IsDownload))
        {
            c.Reviewed.Add(e.Id);
            if (Selection.Safe(e))
            foreach (var s in c.Scenes.Values)
            if (e.Recommended && s == c.Scenes["日常"] || s.Defaults.Contains(e.Group) && (e.Recommended || s == c.Scenes["娱乐"] || e.Group is "地理与制图" or "文献与写作"))
                s.On.Add(e.Id);
        }
        return c;
    }
    public static T Copy<T>(T config) => JsonSerializer.Deserialize<T>(JsonSerializer.Serialize(config))!;
    public static Config Load(string path)
    {
        using var doc = JsonDocument.Parse(File.ReadAllText(path));
        var c = doc.RootElement.Deserialize<Config>() ?? throw new InvalidDataException();
        if (c.Expanded == null || c.FoldedSubs == null || c.Subgroups == null || c.Badges == null || c.WidgetSizes == null || c.Version != 1 || c.Scenes == null || !c.Scenes.ContainsKey(c.Current) || c.Scenes.Count > 50 || c.Size is < 32 or > 72 || c.Opacity is < 30 or > 95 || c.Categories == null || c.Reviewed == null || c.Added == null)
            throw new InvalidDataException("无效配置版本或参数");
        foreach (var q in c.Scenes.Values)
        if (q.SeparateGroups == null || q.SplitGroups == null || q.CardSizes == null || q.WidgetCells == null || q.WidgetCells.Values.Any(v => v == null || v.Row < 0 || v.Column < 0 || v.Row > 10000 || v.Column > 10000 || v.X is < 0 or > 1 || v.Y is < 0 or > 1) || q.Placement == null || q.Placement.Values.Any(g => g == null || g.Values.Any(pin => pin == null || !double.IsFinite(pin.X) || !double.IsFinite(pin.Y))) || q.On == null || q.Off == null || q.Muted == null || q.Orders == null || q.Positions == null || q.Positions.Values.Any(v => v.Length != 2 || v.Any(x => !double.IsFinite(x))))
            throw new InvalidDataException("布局数据损坏");
        if (!doc.RootElement.TryGetProperty(nameof(WidgetGridVersion), out _))
            foreach (var s in c.Scenes.Values)
            if (s.DockMode == "主屏右侧")
                s.DockMode = "左屏优先";
        return c;
    }
    public void Save(string path)
    {
        Directory.CreateDirectory(Path.GetDirectoryName(path)!);
        string temp = path + ".new";
        using (var f = new FileStream(temp, FileMode.Create, FileAccess.Write, FileShare.None))
        {
            JsonSerializer.Serialize(f, this);
            f.Flush(true);
        }
        Load(temp);
        if (File.Exists(path))
        {
            try
            {
                Load(path);
                File.Copy(path, path + ".previous", true);
            }
            catch (JsonException) { }
            catch (InvalidDataException) { }
        }
        File.Move(temp, path, true);
    }
    public string CardGroup(Entry e)
    {
        var cat = Category(e);
        if (e.IsFile)
            return e.IsDownload && cat != "安装包" && !Categories.ContainsKey(e.Id) ? "下载 · " + cat : cat;
        if (!S.SplitGroups.Contains(cat) || !Sections.CanSplit(cat))
            return cat;
        return cat + " · " + Sections.Sub(this, e);
    }
    public bool IsMuted(Entry e) => S.Muted.Contains(Category(e)) || S.Muted.Contains(CardGroup(e));
    public bool Shows(Entry e) => (IncludeDownloads || !e.IsDownload) && (e.IsFile || Reviewed.Contains(e.Id)) && S.Show(e) && !IsMuted(e);
    public int Inbox(IEnumerable<Entry> items) => items.Count(e => !e.IsFile && !Reviewed.Contains(e.Id) && (!e.IsDownload || IncludeDownloads));
    public IEnumerable<IGrouping<string, Entry>> Visible(IEnumerable<Entry> items)
    {
        int Priority(string title)
        {
            int n = Array.IndexOf(Groups, Sections.Parent(title));
            return n < 0 ? 12 : n;
        }
        return items.Where(Shows).Select(e => (Item: e, Card: CardGroup(e)))
         .OrderBy(x =>
         {
             var order = S.Orders.GetValueOrDefault(x.Card) ?? S.Orders.GetValueOrDefault(Sections.Parent(x.Card));
             int n = order?.IndexOf(x.Item.Id) ?? -1;
             return n < 0 ? int.MaxValue : n;
         }).ThenByDescending(x => x.Item.Modified).ThenBy(x => x.Item.Name)
         .GroupBy(x => x.Card, x => x.Item).OrderBy(g => Priority(g.Key));
    }
    public IEnumerable<IGrouping<string, Entry>> DesktopGroups(IEnumerable<Entry> entries)
    {
        // Keep logical keys for drag/drop, hiding and ordering inside each frame.
        int Rank(Entry e)
        {
            if (!S.Nested(Category(e)))
                return int.MaxValue;
            int n = S.Orders.GetValueOrDefault(Category(e))?.IndexOf(e.Id) ?? -1;
            return n < 0 ? int.MaxValue : n;
        }
        return Visible(entries).SelectMany(group => group).OrderBy(Rank)
         .GroupBy(e => !e.IsFile && S.Nested(Category(e)) ? Category(e) : CardGroup(e));
    }
    public void Move(Entry e, string group, string? target, IEnumerable<Entry> entries)
    {
        string last = CardGroup(e);
        bool withinParent = group == Category(e) && S.Nested(group);
        if (last != group && !withinParent)
        {
            var parent = Sections.Parent(group);
            if (parent != group)
            {
                if (e.IsFile)
                    throw new InvalidOperationException("应用子卡片只接收应用，文件请拖到文件分类。");
                Categories[e.Id] = parent;
                Subgroups[e.Id] = group[(parent.Length + 3)..];
            }
            else
            {
                if (group.StartsWith("下载 · "))
                    throw new InvalidOperationException("下载卡片只显示下载目录的原始项目。");
                Categories[e.Id] = group;
                Subgroups.Remove(e.Id);
            }
            if (!S.Nested(group))
                group = CardGroup(e);
        }
        if (S.Nested(Category(e)))
            group = Category(e);
        var order = (S.Nested(group) ? DesktopGroups(entries) : Visible(entries)).FirstOrDefault(g => g.Key == group)?.Select(t => t.Id).Where(id => id != e.Id).ToList() ?? [];
        int index = target == null ? -1 : order.IndexOf(target);
        order.Insert(index < 0 ? order.Count : index, e.Id);
        S.Orders[group] = order;
    }
}
internal record Box(string Title, Entry[] Items, int Size, int Columns, Rect Bounds, int Divisions = 2, int Pending = 0, NestedGrid? Inner = null);
