namespace GridDesk;

// Original category miniatures. Coordinates are in a 32-unit square and scale with DPI.
internal static class Badges
{
    static readonly Dictionary<string, (string start, string end)> Palette = new()
    {
        ["文献与写作"] = ("#FF9479", "#CE4151"),
        ["数据与编程"] = ("#60AFFE", "#365BD3"),
        ["地理与制图"] = ("#4FD2BB", "#137986"),
        ["AI 助手"] = ("#B396FF", "#6744D1"),
        ["日常办公"] = ("#68B8F9", "#1A60CC"),
        ["社交通讯"] = ("#55DDB4", "#16966B"),
        ["浏览器"] = ("#50CFE3", "#2862C5"),
        ["影音娱乐"] = ("#FF8DA0", "#D23566"),
        ["系统工具"] = ("#99ACC5", "#465977"),
        ["游戏平台"] = ("#829AFF", "#4F4BC0"),
        ["游戏插件"] = ("#FFB963", "#E5662B"),
        ["游戏"] = ("#6AD9CE", "#097F88"),
        ["其他应用"] = ("#9EAFC7", "#596E99"),
        ["常用入口"] = ("#FFCB63", "#D78123"),
        ["文件夹"] = ("#FFCF67", "#D98020"),
        ["文档"] = ("#6BBCFE", "#2967C9"),
        ["图片"] = ("#68D4CA", "#238EAA"),
        ["压缩包"] = ("#C29BF2", "#8551BE"),
        ["其他文件"] = ("#A4B8C8", "#4F667F"),
        ["辅助组件"] = ("#749EC5", "#42628B"),
        ["Office"] = ("#FF9857", "#E44828"),
        ["本地模型"] = ("#53AFCA", "#245990"),
        ["Agent 平台"] = ("#AD90F7", "#6648C8"),
        ["AI 对话"] = ("#70CBBB", "#218F82"),
        ["AI 插件"] = ("#7A9DFF", "#4452CE"),
        ["音乐与音频"] = ("#FF829B", "#DB3155"),
        ["安装包"] = ("#54B8E8", "#2366C8"),
        ["待分类"] = ("#F5B564", "#B7702E")
    };
    static readonly Dictionary<string, ImageSource> cache = new();
    internal static string Key(Config config, string category)
    {
        if (config.Badges.TryGetValue(category, out var chosen) && Palette.ContainsKey(chosen))
            return chosen;
        var parent = Sections.Parent(category);
        if (parent != category)
        {
            var label = Sections.Caption(category);
            if (Palette.ContainsKey(label))
                return label;
            if (config.Badges.TryGetValue(parent, out var p) && Palette.ContainsKey(p))
                return p;
            return label switch
            {
                "AI 编程" => "数据与编程",
                "网盘与同步" => "文件夹",
                "工作与会议" => "日常办公",
                "游戏语音" => "游戏",
                "文档与协作" => "文档",
                "搜索与文件管理" => "文件夹",
                "网络与远程" => "浏览器",
                "图片与壁纸" => "图片",
                "终端与命令行" => "数据与编程",
                _ => parent
            };
        }
        if (category.StartsWith("下载 · "))
            category = category[5..];
        if (Palette.ContainsKey(category))
            return category;
        foreach (var pair in new[] { ("论文", "文献与写作"), ("编程", "数据与编程"), ("科研", "地理与制图"), ("地图", "地理与制图"), ("办公", "日常办公"), ("聊天", "社交通讯"), ("影音", "影音娱乐"), ("音乐", "影音娱乐"), ("游戏", "游戏"), ("照片", "图片"), ("工具", "系统工具"), ("常用", "常用入口") })
            if (category.Contains(pair.Item1))
                return pair.Item2;
        return "其他应用";
    }
    internal static void Choose(Config config, string category, string? key)
    {
        if (key == null)
            config.Badges.Remove(category);
        else if (Palette.ContainsKey(key))
            config.Badges[category] = key;
    }
    public static Image Make(Config c, string name, double size = 26) => ByKey(Key(c, name), size);
    public static Image ByKey(string key, double size)
    {
        if (!cache.TryGetValue(key, out var src))
        {
            var colors = Palette[key];
            var art = new DrawingGroup();
            using (var d = art.Open())
            {
                Brush white = Brushes.White, ice = Ui.Brush("#D1F5FFFF"), mist = Ui.Brush("#72FFFFFF"), deep = Ui.Brush("#5E1B3766");
                Pen PenOf(Brush b, double w) => new(b, w)
                {
                    StartLineCap = PenLineCap.Round,
                    EndLineCap = PenLineCap.Round,
                    LineJoin = PenLineJoin.Round
                };
                void Fill(string path, Brush? b = null) => d.DrawGeometry(b ?? white, null, Geometry.Parse(path));
                void Stroke(string path, double w = 1.9, Brush? b = null) => d.DrawGeometry(null, PenOf(b ?? white, w), Geometry.Parse(path));
                void Dot(double x, double y, double r, Brush? b = null) => d.DrawEllipse(b ?? white, null, new(x, y), r, r);
                void Ring(double x, double y, double r, double w = 1.9, Brush? b = null) => d.DrawEllipse(null, PenOf(b ?? white, w), new(x, y), r, r);
                void Tile(double x, double y, double w, double h, double r, Brush b) => d.DrawRoundedRectangle(b, null, new(x, y, w, h), r, r);
                var gradient = new LinearGradientBrush(Ui.Brush(colors.start).Color, Ui.Brush(colors.end).Color, 74);
                d.DrawRoundedRectangle(gradient, null, new(0, 0, 32, 32), 9.5, 9.5);
                d.DrawRoundedRectangle(null, PenOf(Ui.Grad("#B3FFFFFF", "#30FFFFFF"), .9), new(.6, .6, 30.8, 30.8), 9, 9);
                d.PushClip(new RectangleGeometry(new Rect(.9, .9, 30.2, 30.2), 8.8, 8.8));
                Fill("M0,0 H32 V10 Q16,17 0,12 Z", Ui.Grad("#45FFFFFF", "#04FFFFFF"));
                d.Pop();
                var tint = Ui.Brush(colors.end);
                switch (key)
                {
                    case "Office":
                        Tile(6, 8, 13, 17, 2, mist);
                        Tile(10, 6, 16, 19, 2, white);
                        Stroke("M14,11 H22 M14,15 H22 M14,19 H19", 1.9, tint);
                        break;
                    case "本地模型":
                        Stroke("M16,5 L26,10 L16,15 L6,10 Z M6,10 V21 L16,27 L26,21 V10 M16,15 V26", 2.1);
                        break;
                    case "Agent 平台":
                        Stroke("M16,10 V6 M5,15 V20 M27,15 V20", 2.2);
                        Dot(16, 6, 2);
                        Tile(7, 10, 18, 15, 4, white);
                        Tile(11, 14, 3, 5, 1.5, tint);
                        Tile(18, 14, 3, 5, 1.5, tint);
                        break;
                    case "AI 对话":
                        Tile(5, 7, 22, 16, 6, white);
                        Fill("M10,21 V27 L17,22 Z");
                        Dot(11, 15, 1.4, tint);
                        Dot(16, 15, 1.4, tint);
                        Dot(21, 15, 1.4, tint);
                        break;
                    case "AI 插件":
                        Stroke("M12,6 V12 M20,6 V12 M16,20 V26", 2.5);
                        Fill("M8,11 H24 V15 Q24,22 16,22 Q8,22 8,15 Z");
                        break;
                    case "音乐与音频":
                        Stroke("M12,21 V10 L24,7 V18", 2.2);
                        Stroke("M12,13 L24,10", 1.8);
                        Dot(9.5, 22, 3.6);
                        Dot(21.5, 19, 3.6);
                        break;
                    case "文献与写作":
                        Fill("M5.7,8 Q11,6.6 15,9.6 V25 Q10.9,22 5.7,23.7Z", ice);
                        Fill("M17,9.6 Q21,6.6 26.3,8 V23.7 Q21,22 17,25Z");
                        Fill("M20,7.4 L23,6.9 V15 L21.5,13.4 L20,15Z", tint);
                        break;
                    case "数据与编程":
                        Stroke("M11,10 L5.5,16 L11,22 M21,10 L26.5,16 L21,22", 2.7);
                        Stroke("M18.1,7.5 L13.9,24.5", 2.2, ice);
                        break;
                    case "地理与制图":
                        Fill("M5,11 L12,8 V22 L5,25Z M20,11 L27,8 V22 L20,25Z", ice);
                        Fill("M12,8 L20,11 V25 L12,22Z", mist);
                        Fill("M17,19 C15,16 11.5,13.2 11.5,10 A5.5,5.5 0 1 1 22.5,10 C22.5,13.2 19,16 17,19Z", Ui.Brush("#FF7856"));
                        Dot(17, 10, 2.3);
                        break;
                    case "AI 助手":
                        Fill("M13.3,5.5 Q14.8,14 23,15.8 Q14.8,17.7 13.3,26.4 Q11.5,17.7 3.6,15.8 Q11.5,14 13.3,5.5Z");
                        Fill("M23,3.8 Q23.8,8 28,8.7 Q23.8,9.7 23,13.5 Q22,9.7 18,8.7 Q22,8 23,3.8Z M22,19 L23.2,22.2 L26.6,23.4 L23.2,24.5 L22,27.7 L20.9,24.5 L17.6,23.4 L20.9,22.2Z", ice);
                        break;
                    case "日常办公":
                        Stroke("M12,11 V9 Q12,7 14,7 H18 Q20,7 20,9 V11", 2);
                        Tile(5, 10, 22, 15, 3, ice);
                        Fill("M5,13 Q5,10 8,10 H24 Q27,10 27,13 V16 L16,18.5 L5,16Z");
                        Stroke("M5.5,16 L16,18.5 L26.5,16", 1.5, tint);
                        Tile(14, 16.2, 4, 4, 1, tint);
                        break;
                    case "社交通讯":
                        Fill("M14,19 Q15,12 22,12 C30,12 30,22 25,23 L26.5,26.5 L21,24 Q15,24 14,19Z", ice);
                        d.DrawEllipse(white, PenOf(tint, 1.2), new(13.5, 13.8), 9.4, 7.6);
                        Fill("M7.3,18 L6,23 L12,20Z");
                        Dot(10, 13.8, 1.2, tint);
                        Dot(14, 13.8, 1.2, tint);
                        Dot(18, 13.8, 1.2, tint);
                        break;
                    case "浏览器":
                        Dot(16, 16, 10.6);
                        Ring(16, 16, 8.7, .9, Ui.Brush("#7799C4D8"));
                        Fill("M22.4,9.6 L18.5,18.5 L13.5,13.5Z", Ui.Brush("#F0534F"));
                        Fill("M9.6,22.4 L13.5,13.5 L18.5,18.5Z", tint);
                        Dot(16, 16, 1.2);
                        break;
                    case "影音娱乐":
                        Dot(16, 16, 10.4, Ui.Brush("#32FFFFFF"));
                        Ring(16, 16, 10, 1.9, ice);
                        Fill("M13,11.3 Q13,10.3 14,10.9 L21,15.2 Q22.3,16 21,16.8 L14,21.1 Q13,21.7 13,20.7Z");
                        break;
                    case "系统工具":
                        for (int i = 0; i < 8; i++)
                        {
                            d.PushTransform(new RotateTransform(i * 45, 16, 16));
                            Tile(13.9, 5, 4.2, 6, 1.15, white);
                            d.Pop();
                        }
                        Dot(16, 16, 8.5);
                        Dot(16, 16, 4.6, tint);
                        Ring(16, 16, 3.8, 1, deep);
                        break;
                    case "游戏平台":
                        Fill("M4.6,20.7 L16,26.7 L27.4,20.7 V18.2 L16,23.5 L4.6,18.2Z", mist);
                        Fill("M4.6,15.7 L16,21.7 L27.4,15.7 V13.2 L16,18.5 L4.6,13.2Z", ice);
                        Fill("M4.5,11 L16,5.1 L27.5,11 L16,16.8Z");
                        break;
                    case "游戏插件":
                        Fill("M6,10 Q6,8 8,8 H12 A3.4,3.4 0 1 1 18,8 H22 Q24,8 24,10 V14 A3.3,3.3 0 1 1 24,20 V24 Q24,26 22,26 H18 A3.4,3.4 0 1 0 12,26 H8 Q6,26 6,24 V20 A3.3,3.3 0 1 0 6,14Z");
                        break;
                    case "游戏":
                        Fill("M4.5,19.5 L6,12 C6.9,7.4 10,7 13,9 H19 C22,7 25.2,7.5 26,12 L27.5,19.5 C28.6,25 25,26 21,21 L19,19.7 H13 L11,21 C7,26 3.4,25 4.5,19.5Z");
                        Stroke("M8.5,14.5 H14 M11.25,11.75 V17.25", 2, tint);
                        Dot(20, 15.7, 1.6, tint);
                        Dot(23.1, 12.6, 1.6, Ui.Brush("#F4845D"));
                        break;
                    case "其他应用":
                        Tile(6.3, 6.3, 8.4, 8.4, 2.4, white);
                        Tile(17.3, 6.3, 8.4, 8.4, 2.4, ice);
                        Tile(6.3, 17.3, 8.4, 8.4, 2.4, ice);
                        Stroke("M21.5,17.9 V25 M18,21.5 H25", 2.3);
                        break;
                    case "常用入口":
                        Fill("M16,4.5 L19.5,11.7 L27.4,12.8 L21.7,18.5 L23,26.5 L16,22.6 L9,26.5 L10.3,18.5 L4.6,12.8 L12.5,11.7Z");
                        break;
                    case "文件夹":
                        Fill("M5,10 Q5,7.5 7.5,7.5 H13 L16,10 H24 Q27,10 27,13 V22 H5Z", Ui.Brush("#FFFFE2A6"));
                        Tile(5.5, 12.5, 21.5, 12, 2.4, white);
                        break;
                    case "文档":
                        Fill("M8,7 Q8,5 10,5 H18 L24,11 V25 Q24,27 22,27 H10 Q8,27 8,25Z");
                        Fill("M17,5 V12 H24Z", Ui.Brush("#FFA9D7FF"));
                        Stroke("M12,15.5 H20 M12,19 H20 M12,22.5 H17", 1.45, tint);
                        break;
                    case "图片":
                        Tile(5.5, 6.8, 21, 18.4, 3, white);
                        Dot(12, 12.6, 2.4, Ui.Brush("#FFB53B"));
                        Fill("M7.3,21 L12,16 L15,19 L20,13.2 L24.6,18 V23.2 H7.3Z", tint);
                        break;
                    case "安装包":
                        Fill("M5,13 L16,18 L27,13 V23 L16,28 L5,23Z", ice);
                        Fill("M16,18 L27,13 V23 L16,28Z", mist);
                        Stroke("M6,11 L10,9 M22,9 L26,11 M16,5 V14 M12,10 L16,14 L20,10", 2.25);
                        Stroke("M16,19 V26", 1.3, tint);
                        break;
                    case "压缩包":
                        Tile(7.5, 5, 17, 22, 3, white);
                        for (int j = 0; j < 5; j++)
                            Tile(13.6 + 2.4 * (j % 2), 5 + j * 2.4, 2.4, 2.4, 0, tint);
                        Tile(13, 17, 6, 7, 1.5, tint);
                        Tile(14.5, 21, 3, 1.5, .5, white);
                        break;
                    case "其他文件":
                        Tile(5, 9, 14, 17, 2.1, mist);
                        Tile(8, 6.5, 14, 17, 2.1, ice);
                        Tile(11, 4.5, 15, 17, 2.1, white);
                        for (int i = 0; i < 3; i++)
                            Dot(14.5 + 4 * i, 13.3, 1.2, tint);
                        break;
                    case "辅助组件":
                        for (int j = 0; j < 4; j++)
                        {
                            d.PushTransform(new RotateTransform(90 * j, 16, 16));
                            Stroke("M11,5 V9 M16,5 V9 M21,5 V9", 1.6, ice);
                            d.Pop();
                        }
                        Tile(8, 8, 16, 16, 3, white);
                        Tile(11.6, 11.6, 8.8, 8.8, 1.8, tint);
                        break;
                    case "待分类":
                        Tile(5, 7.2, 22, 17.6, 4, white);
                        Stroke("M12.6,13 A3.3,3.2 0 1 1 17.4,15 Q16,15.6 16,17", 2, tint);
                        Dot(16, 20.2, 1.24, tint);
                        break;
                    default:
                        throw new ArgumentOutOfRangeException(nameof(key));
                }
            }
            src = new DrawingImage(art);
            src.Freeze();
            cache[key] = src;
        }
        var icon = new Image { Source = src, Width = size, Height = size, Stretch = Stretch.Uniform };
        System.Windows.Automation.AutomationProperties.SetName(icon, key);
        return icon;
    }
    public static void Pick(FrameworkElement anchor, Config config, string category, Action<string?> choose)
    {
        var popup = new System.Windows.Controls.Primitives.Popup { PlacementTarget = anchor, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom, AllowsTransparency = true, StaysOpen = false, VerticalOffset = 5 };
        popup.Child = PickerPanel(config, category, choose, () => popup.IsOpen = false);
        popup.IsOpen = true;
    }
    internal static Border PickerPanel(Config config, string category, Action<string?> choose, Action dismiss)
    {
        var menu = new StackPanel { Margin = new Thickness(12), Width = 490 };
        var title = Light.T(category + " · 更换图标", 14, Light.Ink, true);
        title.Margin = new Thickness(6, 2, 5, 8);
        menu.Children.Add(title);
        var grid = new System.Windows.Controls.Primitives.UniformGrid { Columns = 7 };
        menu.Children.Add(grid);
        var current = Key(config, category);
        void Finish(string? key)
        {
            dismiss();
            choose(key);
        }
        foreach (string key in Config.Groups)
        {
            var b = Light.B("", () => Finish(key));
            b.Padding = new Thickness(1, 6, 1, 5);
            b.Margin = new Thickness(1);
            b.ToolTip = key;
            b.HorizontalAlignment = HorizontalAlignment.Stretch;
            if (key == current)
                b.Background = Ui.Brush("#DFEDFF");
            var content = new StackPanel();
            content.Children.Add(ByKey(key, 29));
            var label = Light.T(key, 11, key == current ? Light.Blue : Light.Dim);
            label.Margin = new(0, 4, 0, 0);
            label.HorizontalAlignment = HorizontalAlignment.Center;
            content.Children.Add(label);
            b.Content = content;
            System.Windows.Automation.AutomationProperties.SetName(b, key);
            grid.Children.Add(b);
        }
        var actions = Ui.GridOf(0, 110);
        actions.Margin = new(2, 8, 2, 0);
        Ui.Add(actions, Light.B("恢复默认图标", () => Finish(null), "\uE777", "tint"));
        Ui.Add(actions, Light.B("取消", dismiss, "", "line"), 1);
        menu.Children.Add(actions);
        var frame = Ui.Frame(menu, 16, Brushes.White, Light.Edge);
        frame.Margin = new(9);
        frame.Effect = new System.Windows.Media.Effects.DropShadowEffect { Opacity = .24, BlurRadius = 10, ShadowDepth = 2 };
        frame.PreviewKeyDown += (_, e) => { if (e.Key == System.Windows.Input.Key.Escape) dismiss(); };
        return frame;
    }
    public static FrameworkElement Dots()
    {
        var d = new DrawingGroup();
        using (var dc = d.Open())
        for (int n = 0; n < 3; n++)
            dc.DrawEllipse(Brushes.White, null, new Point(n * 5.7, 0), 1.45, 1.45);
        var art = new DrawingImage(d);
        art.Freeze();
        return new Image { Source = art, Width = 15, Height = 4, Stretch = Stretch.Uniform, IsHitTestVisible = false };
    }
}
