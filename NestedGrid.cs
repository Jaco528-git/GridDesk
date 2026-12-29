namespace GridDesk;

// A section does not own a window. Layout, rendering and wheel stops use the same rows.
internal sealed class NestedGrid
{
    internal sealed record Section(string Key, string Icon, Entry[] Items);
    internal sealed record Band(Section[] Parts, int Rows);
    readonly List<Band> bands = [];
    readonly int columns, pitch;
    const int Caption = 24, Inset = 3, Gap = 7;
    internal readonly List<double> Stops = [];
    internal int Count => bands.Sum(b => b.Parts.Count(s => s.Key.Length != 0));
    internal bool Framed(Entry item) => bands.Any(b => b.Parts.Any(s => s.Key.Length != 0 && s.Items.Contains(item)));
    internal string Signature { get; private set; } = "";
    NestedGrid(int cols, int size)
    {
        columns = cols;
        pitch = size + 25;
    }

    internal static Section[] SectionsOf(Config cfg, Entry[] entries)
    {
        if (entries.Length < 6)
            return [];
        var groups = entries.GroupBy(cfg.CardGroup).ToArray();
        var sections = groups.Where(g => g.Count() >= 2)
         .Select(g => new Section(g.Key, Badges.Key(cfg, g.Key), g.ToArray()))
         .OrderByDescending(g => g.Items.Length).ThenBy(g => g.Key, StringComparer.Ordinal).ToList();
        if (sections.Count < 2)
            return [];
        var loose = groups.Where(g => g.Count() == 1).SelectMany(g => g).ToArray();
        if (loose.Length > 0)
            sections.Add(new("", "", loose));
        return sections.ToArray();
    }
    internal static NestedGrid Build(Section[] sections, int columns, int size)
    {
        var plan = new NestedGrid(columns, size);
        int y = 0;
        for (int i = 0; i < sections.Length;)
        {
            var first = sections[i++];
            bool pair = columns >= 4 && first.Items.Length <= columns / 2 && i < sections.Length && sections[i].Items.Length <= columns / 2;
            Section[] parts = pair ? [first, sections[i++]] : [first];
            int width = columns / parts.Length;
            int depth = (first.Items.Length + width - 1) / width;
            plan.bands.Add(new(parts, depth));
            for (int n = 0; n < depth; n++)
                plan.Stops.Add(y + n * plan.pitch);
            y += (first.Key.Length == 0 ? 0 : Caption) + depth * plan.pitch + Inset + Gap;
        }
        plan.Signature = string.Join("|", sections.Select(x => x.Key + ":" + x.Icon + ":" + string.Join(",", x.Items.Select(e => e.Id))));
        return plan;
    }
    internal int HeightFor(int availableRows)
    {
        int height = 0;
        foreach (var band in bands)
        {
            if (availableRows <= 0)
                break;
            int take = Math.Min(band.Rows, availableRows);
            height += (height > 0 ? Gap : 0) + (band.Parts[0].Key.Length == 0 ? 0 : Caption) + pitch * take + Inset;
            availableRows -= take;
        }
        return height;
    }
    internal double Wheel(double offset, int delta, double max)
    {
        if (delta < 0)
            return Math.Min(max, Stops.FirstOrDefault(x => x > offset + .5, max));
        return Stops.LastOrDefault(x => x < offset - .5, 0);
    }
    internal StackPanel Render(Dictionary<string, Border> cells, Action<string, string> drop)
    {
        var body = new StackPanel { Margin = new(0, 1, 0, 1) };
        foreach (var band in bands)
        {
            var row = Ui.GridOf(0, Gap, 0);
            if (body.Children.Count > 0)
                row.Margin = new(0, Gap, 0, 0);
            int col = 0;
            foreach (var section in band.Parts)
            {
                string key = section.Key;
                var inside = new StackPanel();
                if (key.Length != 0)
                {
                    var header = Ui.GridOf(9, 0, 21);
                    header.Height = Caption - 2;
                    header.Margin = new(9, 0, 8, 0);
                    var accent = section.Icon switch
                    {
                        "AI 对话" or "社交通讯" => "#85EDCB",
                        "Agent 平台" or "AI 助手" => "#CFB3FF",
                        "Office" or "游戏插件" => "#FFC599",
                        "音乐与音频" or "影音娱乐" => "#FFABC0",
                        "本地模型" or "浏览器" => "#7FE3EF",
                        "AI 插件" or "游戏" => "#B1BEFF",
                        _ => "#A4D5FF"
                    };
                    Ui.Add(header, new System.Windows.Shapes.Ellipse { Width = 5, Height = 5, Fill = Ui.Brush(accent), HorizontalAlignment = HorizontalAlignment.Left });
                    var text = Ui.Text(Sections.Caption(key), 12, "#FFF6FAFF", true);
                    text.ToolTip = key;
                    Ui.Add(header, text, 1);
                    var count = Ui.Text(section.Items.Length.ToString(), 11, "#DCE6F2FF");
                    count.HorizontalAlignment = HorizontalAlignment.Right;
                    Ui.Add(header, count, 2);
                    inside.Children.Add(header);
                }
                int cols = Math.Min(columns / band.Parts.Length, section.Items.Length);
                var entries = new Grid { Margin = new(2, 0, 2, Inset) };
                for (int i = 0; i < cols; i++)
                    entries.ColumnDefinitions.Add(new ColumnDefinition());
                for (int i = 0; i < section.Items.Length; i++)
                {
                    if (i % cols == 0)
                        entries.RowDefinitions.Add(new RowDefinition { Height = new GridLength(pitch) });
                    Ui.Add(entries, cells[section.Items[i].Id], i % cols, i / cols);
                }
                inside.Children.Add(entries);
                if (key.Length == 0)
                {
                    if (band.Parts.Length == 1)
                        Grid.SetColumnSpan(inside, 3);
                    else
                        inside.VerticalAlignment = VerticalAlignment.Center;
                    Ui.Add(row, inside, col);
                    continue;
                }
                var frame = Ui.Frame(inside, 13, Ui.Grad("#24FFFFFF", "#12FFFFFF"), "#41FFFFFF");
                frame.Tag = key;
                frame.AllowDrop = true;
                frame.Drop += (_, args) =>
                {
                    if (args.Data.GetData("GridDesk.Id") is string id)
                    {
                        args.Handled = true;
                        drop(key, id);
                    }
                };
                if (band.Parts.Length == 1)
                    Grid.SetColumnSpan(frame, 3);
                Ui.Add(row, frame, col);
                col += 2;
            }
            body.Children.Add(row);
        }
        return body;
    }
}
