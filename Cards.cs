namespace GridDesk;

internal static class Ui
{
    public static SolidColorBrush Brush(string hex)
    {
        var b = new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex));
        b.Freeze();
        return b;
    }
    public static LinearGradientBrush Grad(string a, string b) => new(Brush(a).Color, Brush(b).Color, 90);
    public static TextBlock Text(string s, double size = 14, string color = "#F4F8FF", bool strong = false) => new() { Text = s, FontSize = size, Foreground = Brush(color), FontWeight = strong ? FontWeights.SemiBold : FontWeights.Normal, VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    public static TextBlock Glyph(string code, double size = 16, string color = "#F4F8FF")
    {
        var t = Text(code, size, color);
        t.FontFamily = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");
        t.HorizontalAlignment = HorizontalAlignment.Center;
        return t;
    }
    public static void Add(Panel p, UIElement child, int col = 0, int row = 0)
    {
        Grid.SetColumn(child, col);
        Grid.SetRow(child, row);
        p.Children.Add(child);
    }
    public static Button Btn(string name, Action click, bool main = false)
    {
        var b = new Button { Content = name, Foreground = Brushes.White, Background = Brush(main ? "#2776D8" : "#344457"), BorderThickness = new Thickness(0), FontSize = 14, Cursor = Cursors.Hand, Padding = new Thickness(13, 8, 13, 8), Margin = new Thickness(3) };
        b.Template = Template;
        b.Click += (_, _) => click();
        return b;
    }
    static readonly ControlTemplate Template = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
 <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="Button">
 <Border x:Name="face" Background="{TemplateBinding Background}" CornerRadius="9" Padding="{TemplateBinding Padding}"><ContentPresenter HorizontalAlignment="Center" VerticalAlignment="Center"/></Border>
 <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter TargetName="face" Property="Background" Value="#566C84"/></Trigger>
 <Trigger Property="IsPressed" Value="True"><Setter TargetName="face" Property="Opacity" Value="0.7"/></Trigger></ControlTemplate.Triggers></ControlTemplate>
 """);
    public static Grid GridOf(params int[] widths)
    {
        var g = new Grid();
        foreach (var w in widths)
            g.ColumnDefinitions.Add(new()
            {
                Width = w == 0 ? new GridLength(1, GridUnitType.Star) : new GridLength(w)
            });
        return g;
    }
    public static MenuItem Option(string title, Action action)
    {
        var mi = new MenuItem { Header = title };
        mi.Click += (_, _) => action();
        return mi;
    }
    public static FrameworkElement Sky()
    {
        var panel = new Canvas { Width = 30, Height = 28, VerticalAlignment = VerticalAlignment.Center };
        var sun = new System.Windows.Shapes.Ellipse { Width = 16, Height = 16, Fill = Grad("#FFDF6F", "#FF982C") };
        Canvas.SetLeft(sun, 2);
        Canvas.SetTop(sun, 2);
        panel.Children.Add(sun);
        var cloud = new System.Windows.Shapes.Path { Data = Geometry.Parse("M8,24 C2,24 1,15 8,14 C9,6 21,5 23,14 C30,13 32,23 25,24 Z"), Fill = Grad("#FFFFFF", "#BDD8EF"), Stroke = Brush("#62FFFFFF"), StrokeThickness = .6 };
        panel.Children.Add(cloud);
        return panel;
    }
    public static Border Frame(UIElement content, double radius, Brush fill, string border = "#54FFFFFF") => new() { CornerRadius = new(radius), Background = fill, BorderBrush = Brush(border), BorderThickness = new(1), Child = content };

}
internal static class Icons
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Info
    {
        public IntPtr icon; public int index; public uint attributes; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string name; [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 80)] public string type;
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode)] static extern IntPtr SHGetFileInfo(string path, uint attr, out Info info, uint len, uint flags);
    [DllImport("user32.dll")] static extern bool DestroyIcon(IntPtr icon);
    [ComImport, Guid("bcc18b79-ba16-442f-80c4-8a59c30c463b"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface ImageFactory
    {
        [PreserveSig] int GetImage(Dimensions size, uint flags, out IntPtr bitmap);
    }
    [StructLayout(LayoutKind.Sequential)]
    struct Dimensions
    {
        public int width, height;
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, PreserveSig = true)]
    static extern int SHCreateItemFromParsingName(string name, IntPtr bind, ref Guid id, [MarshalAs(UnmanagedType.Interface)] out ImageFactory obj);
    [DllImport("gdi32.dll")] static extern bool DeleteObject(IntPtr handle);
    [StructLayout(LayoutKind.Sequential)]
    struct BitmapInfo
    {
        public int Type, Width, Height, Stride; public ushort Planes, Bpp; public IntPtr Pixels;
    }
    [DllImport("gdi32.dll")] static extern int GetObjectW(IntPtr bitmap, int len, ref BitmapInfo data);
    static BitmapSource? Large(string path)
    {
        Guid id = typeof(ImageFactory).GUID;
        if (SHCreateItemFromParsingName(path, IntPtr.Zero, ref id, out var factory) != 0)
            return null;
        try
        {
            if (factory.GetImage(new()
            {
                width = 64,
                height = 64
            }, 4, out var h) != 0 || h == 0)
                return null;
            try
            {
                var bits = new BitmapInfo();
                if (GetObjectW(h, Marshal.SizeOf<BitmapInfo>(), ref bits) == 0 || bits.Pixels == 0 || bits.Bpp != 32 || bits.Width < 1 || bits.Height < 1 || bits.Width > 1024 || bits.Height > 1024 || bits.Stride != bits.Width * 4)
                    return null;
                var pixels = new byte[bits.Height * bits.Stride];
                for (int line = 0; line < bits.Height; line++)
                    Marshal.Copy(bits.Pixels + (bits.Height - 1 - line) * bits.Stride, pixels, line * bits.Stride, bits.Stride);
                bool clear = true;
                for (int i = 3; i < pixels.Length; i += 4)
                if (pixels[i] != 0)
                {
                    clear = false;
                    break;
                }
                if (clear)
                    return null;
                var bmp = BitmapSource.Create(bits.Width, bits.Height, 96, 96, PixelFormats.Bgra32, null, pixels, bits.Stride);
                bmp.Freeze();
                return bmp;
            }
            finally { DeleteObject(h); }
        }
        finally { Marshal.ReleaseComObject(factory); }
    }
    static System.Collections.Concurrent.ConcurrentDictionary<string, ImageSource?> cache = new();
    static readonly System.Collections.Concurrent.BlockingCollection<(Entry item, WeakReference<Border> target)> work = new();
    static Icons()
    {
        var thread = new Thread(() =>
        {
            foreach (var pair in work.GetConsumingEnumerable())
            {
                if (!pair.target.TryGetTarget(out var border))
                    continue;
                try
                {
                    Load(pair.item.Path);
                    if (!border.Dispatcher.HasShutdownStarted)
                        border.Dispatcher.BeginInvoke(DispatcherPriority.Background, new Action(() => { if (border.IsLoaded) border.Child = Art(pair.item, 27); }));
                }
                catch { }
            }
        })
        {
            IsBackground = true,
            Name = "GridDesk.Icons"
        };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
    }
    internal static void Small(Entry e, Border target)
    {
        if (e.IsDownload || e.Group == "安装包" || e.Path.Length == 0)
        {
            target.Child = Art(e, 27);
            return;
        }
        if (cache.ContainsKey(e.Path))
        {
            target.Child = Art(e, 27);
            return;
        }
        work.Add((e, new(target)));
    }
    public static ImageSource? Load(string path)
    {
        if (cache.TryGetValue(path, out var img))
            return img;
        if (path.Length > 0 && !path.StartsWith(@"\\") && Path.IsPathFullyQualified(path) || path.StartsWith("shell:"))
        {
            try
            {
                img = Large(path);
            }
            catch { }
        }
        if (img == null && path.Length > 0 && !path.StartsWith("shell:") && !path.StartsWith(@"\\") && SHGetFileInfo(path, 0, out var info, (uint)Marshal.SizeOf<Info>(), 0x100) != 0 && info.icon != 0)
        {
            try
            {
                var raw = Imaging.CreateBitmapSourceFromHIcon(info.icon, Int32Rect.Empty, BitmapSizeOptions.FromEmptyOptions());
                raw.Freeze();
                img = raw;
            }
            catch { }
            finally { DestroyIcon(info.icon); }
        }
        if (cache.Count > 600)
            cache.Clear();
        cache[path] = img;
        return img;
    }
    public static FrameworkElement Art(Entry e, int size)
    {
        if (e.IsDownload || e.Group == "安装包")
        {
            var key = e.IsFolder ? "文件夹" : !e.IsFile ? "待分类" : e.Group;
            if (!Config.Groups.Contains(key))
                key = "其他文件";
            return Badges.ByKey(key, size);
        }
        var image = Load(e.Path);
        FrameworkElement inside;
        if (image != null)
            inside = new Image { Source = image, Margin = new Thickness(size * .085), Stretch = Stretch.Uniform };
        else
        {
            var text = Ui.Text(e.Name.Length == 0 ? "·" : e.Name[..1], size * .53, "#3969A7", true);
            text.HorizontalAlignment = HorizontalAlignment.Center;
            inside = text;
        }
        RenderOptions.SetBitmapScalingMode(inside, BitmapScalingMode.HighQuality);

        var frame = Ui.Frame(inside, size * .245, Ui.Grad("#FFFFFFFF", "#DBE4F1"), "#CCFFFFFF");
        frame.Height = frame.Width = size;
        return frame;
    }
}
internal class Card : Window
{
    internal Func<bool>? Editing;
    public Box Box; public TextBlock? Weather;
    internal Func<Func<Rect, Rect>?>? SnapPreview;
    readonly FileSelection selection;
    internal Action<Entry[]>? RecycleSelection;
    internal static bool FileModeFor(Entry item) => item.IsFile;
    internal static bool OpenClick(Entry item, int clicks) => !FileModeFor(item) || clicks == 2;
    internal void SelectFile(Border? cell, bool ctrl = false, bool right = false) => selection.Select(cell, ctrl, right);
    void RequestRecycle()
    {
        if (selection.Active)
            return;
        var batch = selection.Files;
        if (batch.Length == 0 || !batch.All(Recycle.Eligible))
            return;
        RecycleSelection?.Invoke(batch);
    }
    internal bool FileKey(Key key, ModifierKeys modifiers, bool repeat)
    {
        if (key == Key.Escape)
        {
            if (selection.Active)
                selection.End(true);
            else
                selection.Clear();
            return true;
        }
        if (selection.Count == 0 || selection.Active || modifiers != ModifierKeys.None || Mouse.Captured != null)
            return false;
        if (key != Key.Enter && key != Key.Delete)
            return false;
        if (!repeat)
        {
            if (key == Key.Enter && selection.Count == 1)
                act("open", selection.Files.Single(), null);
            if (key == Key.Delete)
                RequestRecycle();
        }
        return true;
    }
    readonly bool locked, canSecond;
    static bool IsLocked(Config c, string name) => c.S.Pins(ScreenMap.Read().Profile).GetValueOrDefault(name)?.Locked == true;
    void GridOptions(ContextMenu menu)
    {
        var sub = new MenuItem { Header = "位置与显示器" };
        sub.Items.Add(Ui.Option("移到主屏", () => act("main", null, Box.Title)));
        var second = Ui.Option("移到副屏", () => act("other", null, Box.Title));
        second.IsEnabled = canSecond;
        sub.Items.Add(second);
        sub.Items.Add(Ui.Option("自动安排这张卡片", () => act("auto", null, Box.Title)));
        menu.Items.Add(sub);
        menu.Items.Add(Ui.Option(locked ? "解除固定" : "固定当前位置", () => act("pin", null, Box.Title)));
    }
    public bool Same(Box b, Config other)
    {
        if (b.Inner?.Signature != Box.Inner?.Signature || b.Pending != Box.Pending || cfg.S.CardSizes.GetValueOrDefault(Box.Title) != other.S.CardSizes.GetValueOrDefault(b.Title) || Badges.Key(cfg, Box.Title) != Badges.Key(other, b.Title) || locked != IsLocked(other, b.Title) || canSecond != (other.S.Dual && ScreenMap.Read().Other.HasValue) || b.Title != Box.Title || b.Bounds != Box.Bounds || b.Columns != Box.Columns || b.Size != Box.Size || cfg.Glass != other.Glass || cfg.Opacity != other.Opacity || cfg.Current != other.Current || !b.Items.SequenceEqual(Box.Items))
            return false;
        return Math.Abs(Left - b.Bounds.Left) < 1 && Math.Abs(Top - b.Bounds.Top) < 1;
    }
    readonly Config cfg; readonly Action<string, Entry?, string?> act; Point start; bool moved;
    public Card(Config config, Box box, Action<string, Entry?, string?> action, string weather, FileSelection? shared = null)
    {
        selection = shared ?? new FileSelection();
        cfg = config;
        Box = box;
        act = action;
        locked = IsLocked(config, box.Title);
        canSecond = config.S.Dual && ScreenMap.Read().Other.HasValue;
        var r = box.Bounds;
        UseLayoutRounding = true;
        WindowStyle = WindowStyle.None;
        ResizeMode = ResizeMode.NoResize;
        ShowActivated = false;
        ShowInTaskbar = false;
        AllowsTransparency = !config.Glass;
        Background = Brushes.Transparent;
        Left = r.Left;
        Top = r.Top;
        Width = r.Width;
        Height = r.Height;
        FontFamily = new FontFamily("Segoe UI, Microsoft YaHei UI");
        Title = "GridDesk · " + box.Title;
        var surface = new DockPanel { Margin = new Thickness(10, 0, 10, 7) };
        var outer = Ui.Frame(surface, config.Glass ? 8 : Math.Min(24, box.Size * .47),
         Ui.Grad("#" + Math.Min(249, (int)(config.Opacity * 2.55 + 17)).ToString("X2") + "34404F", "#" + ((int)(config.Opacity * 2.55)).ToString("X2") + "101A28"), "#85EBF6FF");
        bool hasFiles = box.Items.Any(FileModeFor);
        Content = outer;
        SourceInitialized += (_, _) => { if (!Native.Attach(this, config.Glass, hasFiles) && config.Glass) outer.Background = Ui.Brush("#EE253344"); };
        if (box.Title == "@inbox")
        {
            surface.Margin = new(12, 0, 10, 0);
            var bar = Ui.GridOf(34, 0, 64);
            bar.Background = Brushes.Transparent;
            Ui.Add(bar, Badges.ByKey("待分类", 27));
            var title = Ui.Text("待归入  " + box.Pending, 14, "#FFFFFF", true);
            title.Margin = new(6, 0, 2, 0);
            title.ToolTip = "新发现的应用待确认，拖动此处可移动卡片";
            Ui.Add(bar, title, 1);
            var inbox = Ui.Btn("核对", () => act("inbox", null, null));
            inbox.Padding = new(4, 4, 4, 4);
            inbox.Height = 32;
            inbox.Background = Ui.Brush("#503288DF");
            Ui.Add(bar, inbox, 2);
            var options = new ContextMenu();
            options.Items.Add(Ui.Option("查看待归入应用", () => act("inbox", null, null)));
            GridOptions(options);
            Flyouts.Style(options);
            bar.ContextMenu = options;
            surface.Children.Add(bar);
            DragHeader(title);
            return;
        }
        if (box.Title == "@weather")
        {
            outer.CornerRadius = new(config.Glass ? 8 : 27);
            surface.Margin = new(12, 0, 12, 0);
            var strip = Ui.GridOf(32, 0, 1, 100, 38);
            Ui.Add(strip, Ui.Sky());
            Weather = Ui.Text(weather, 14);
            Weather.ToolTip = weather + (cfg.Online ? " · Open-Meteo" : "");
            Weather.Margin = new(6, 0, 5, 0);
            Ui.Add(strip, Weather, 1);
            Ui.Add(strip, new Border { Background = Ui.Brush("#55EEF8FF"), Margin = new(0, 14, 0, 14) }, 2);
            var modes = Ui.Btn("", () => { });
            modes.ToolTip = "切换场景 · " + cfg.Current;
            modes.Content = Flyouts.SwitchLabel(cfg.Current);
            modes.Height = 34;
            modes.Padding = new(4, 0, 4, 0);
            modes.Margin = new(8, 0, 2, 0);
            modes.Background = Ui.Brush("#23FFFFFF");
            System.Windows.Automation.AutomationProperties.SetName(modes, "切换场景，当前为" + cfg.Current);
            modes.Click += (_, _) => Flyouts.Open(Flyouts.Scenes(cfg, k => act("scene", null, k)), modes);
            Ui.Add(strip, modes, 3);
            var gear = Ui.Btn("", () => act("manage", null, null));
            gear.ToolTip = "管理桌面";
            gear.Content = Ui.Glyph("\uE713", 17);
            gear.Background = Brushes.Transparent;
            gear.Padding = new(4);
            Ui.Add(strip, gear, 4);
            var options = new ContextMenu();
            GridOptions(options);
            options.Items.Add(Ui.Option("管理桌面…", () => act("manage", null, null)));
            Flyouts.Style(options);
            strip.ContextMenu = options;
            surface.Children.Add(strip);
            DragHeader(Weather);
            return;
        }
        var header = Ui.GridOf(r.Width < 220 ? 29 : 38, 0, r.Width < 220 ? 28 : 38);
        header.Height = 40;
        header.Background = Brushes.Transparent;
        DockPanel.SetDock(header, Dock.Top);
        var emblem = Badges.Make(config, box.Title, r.Width < 220 ? 25 : 27);
        emblem.ToolTip = box.Title;
        Ui.Add(header, emblem);
        var name = Ui.Text((box.Title.StartsWith("下载 · ") || box.Title == "安装包") ? box.Title + "  " + box.Items.Length : Sections.Caption(box.Title), r.Width < 220 ? 13 : 16, "#FAFBFF", true);
        name.ToolTip = box.Title + (locked ? " · 已固定" : "");
        name.Margin = new(4, 0, 0, 0);
        Ui.Add(header, name, 1);
        var more = Ui.Btn("", () => { });
        more.Content = Badges.Dots();
        more.Padding = new(0);
        more.Margin = new(0);
        more.MinWidth = 0;
        more.Width = 28;
        more.Height = 30;
        more.ToolTip = "分组菜单";
        more.Background = Ui.Brush("#12FFFFFF");
        System.Windows.Automation.AutomationProperties.SetName(more, "分组菜单");
        Ui.Add(header, more, 2);
        var menuGroup = new ContextMenu();
        menuGroup.Items.Add(new Separator());
        menuGroup.Items.Add(Ui.Option("管理桌面", () => act("manage", null, null)));
        menuGroup.Items.Add(Ui.Option("更换分类图标", () => Dispatcher.BeginInvoke(() => Badges.Pick(more, cfg, box.Title, k => act("badge", null, k)))));
        var dimensions = new MenuItem { Header = "卡片大小" };
        foreach (var (mode, label) in new[] { ("自动", "随内容调整"), ("紧凑", "最多两行"), ("窄卡", "两列两行"), ("单行", "滚动浏览"), ("展开", "按数量增高") })
        {
            var pick = Ui.Option(mode, () => act("size", null, mode));
            pick.InputGestureText = label;
            pick.IsChecked = cfg.S.CardSizes.GetValueOrDefault(box.Title, "自动") == mode;
            if (pick.IsChecked)
                dimensions.InputGestureText = mode;
            dimensions.Items.Add(pick);
        }
        menuGroup.Items.Add(dimensions);
        GridOptions(menuGroup);
        menuGroup.Items.Add(Ui.Option("隐藏这组", () => act("mute", null, box.Title)));
        menuGroup.Items.Add(new Separator());
        menuGroup.Items.Add(Ui.Option("重排当前场景", () => act("reset", null, null)));
        menuGroup.Items.Add(Ui.Option("退出并恢复桌面", () => act("exit", null, null)));
        Flyouts.Style(menuGroup, 222, Flyouts.Title(cfg, box.Title, box.Items.Length));
        header.ContextMenu = menuGroup;
        more.Click += (_, _) => Flyouts.Open(menuGroup, more);
        header.MouseLeftButtonDown += (_, e) => { if (!more.IsMouseOver) BeginMove(e); };
        surface.Children.Add(header);
        var grid = new Grid { Margin = new Thickness(0, 2, 0, 1) };
        for (int i = 0; i < box.Columns; i++)
            grid.ColumnDefinitions.Add(new ColumnDefinition());
        var viewport = new Grid { ClipToBounds = true };
        var overlay = new Canvas { IsHitTestVisible = false, ClipToBounds = true };
        PreviewMouseDown += (_, _) => { if (!viewport.IsMouseOver) selection.Clear(); };
        if (hasFiles)
        {
            PreviewKeyDown += (_, e) => { if (IsActive && viewport.IsKeyboardFocusWithin && FileKey(e.Key, Keyboard.Modifiers, e.IsRepeat)) e.Handled = true; };
        }
        var innerCells = box.Inner == null ? null : new Dictionary<string, Border>();
        int index = 0;
        var rows = Math.Max(1, (box.Items.Length + box.Columns - 1) / box.Columns);
        var rowHeight = Math.Max(LayoutEngine.Height(box.Size, box.Items, box.Title), Math.Floor((r.Height - LayoutEngine.Chrome) / rows));
        foreach (var item in box.Items)
        {
            if (innerCells == null && index % box.Columns == 0)
                grid.RowDefinitions.Add(new()
                {
                    Height = new GridLength(rowHeight)
                });
            var panel = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
            panel.Children.Add(Icons.Art(item, box.Size));
            var label = Ui.Text(item.Name is "Google Chrome" ? "Chrome" : item.Name is "Microsoft Edge" ? "Edge" : item.Name, box.Size < 40 ? 11 : 12);
            if (item.IsFile && box.Title != "常用入口")
            {
                label.TextWrapping = TextWrapping.Wrap;
                label.MaxHeight = 32;
                label.LineHeight = 16;
                label.LineStackingStrategy = LineStackingStrategy.BlockLineHeight;
            }
            label.TextAlignment = TextAlignment.Center;
            label.Margin = new(1, 4, 1, 0);
            label.Effect = new System.Windows.Media.Effects.DropShadowEffect { ShadowDepth = 1, BlurRadius = 3, Opacity = .7 };
            panel.Children.Add(label);
            var cell = Ui.Frame(panel, 12, Brushes.Transparent, "#00000000");
            cell.ToolTip = item.Name;
            cell.Cursor = Cursors.Hand;
            cell.Tag = item;
            bool fileMode = FileModeFor(item), recyclable = Recycle.Eligible(item), ctrl = false;
            int clicks = 0;
            if (fileMode)
            {
                cell.Focusable = true;
                cell.Cursor = Cursors.Arrow;
                cell.ToolTip = item.Name + (item.Group == "安装包" ? "\n" + (item.IsDownload ? "下载目录" : "桌面") + " · 单击选中，双击运行" : "\n单击选中，双击打开") + (recyclable ? "，Ctrl 多选，Delete 移到回收站" : "");
                System.Windows.Automation.AutomationProperties.SetName(cell, item.Name);
                cell.MouseRightButtonDown += (_, _) => { cell.Focus(); SelectFile(cell, right: true); };
            }
            cell.MouseEnter += (_, _) => selection.Paint(cell);
            cell.MouseLeave += (_, _) => selection.Paint(cell);
            cell.MouseLeftButtonDown += (_, e) =>
            {
                ctrl = fileMode && Keyboard.Modifiers.HasFlag(ModifierKeys.Control);
                clicks = e.ClickCount;
                if (fileMode)
                {
                    cell.Focus();
                    SelectFile(cell, ctrl);
                }
                else
                    selection.Clear();
                start = e.GetPosition(this);
                moved = false;
                cell.CaptureMouse();
                e.Handled = true;
            };
            cell.MouseMove += (_, e) =>
            {
                if (!cell.IsMouseCaptured || e.LeftButton != MouseButtonState.Pressed || (e.GetPosition(this) - start).Length < 7)
                    return;
                moved = true;
                cell.ReleaseMouseCapture();
                if (ctrl)
                    return;
                DragDrop.DoDragDrop(cell, new DataObject("GridDesk.Id", item.Id), DragDropEffects.Move);
            };
            cell.MouseLeftButtonUp += (_, e) => { if (!cell.IsMouseCaptured) return; cell.ReleaseMouseCapture(); if (!ctrl && !moved && cell.IsMouseOver && OpenClick(item, clicks)) act("open", item, null); };
            var menu = new ContextMenu();
            menu.Items.Add(Ui.Option("打开", () => act("open", item, null)));
            if (!item.Path.StartsWith("shell:"))
                menu.Items.Add(Ui.Option("打开所在位置", () => act("folder", item, null)));
            menu.Items.Add(Ui.Option("复制路径", () => act("copy", item, null)));
            menu.Items.Add(Ui.Option("从当前场景隐藏", () => act("hide", item, null)));
            if (recyclable)
            {
                menu.Items.Add(new Separator());
                void RecycleHere()
                {
                    if (!selection.Contains(cell))
                        SelectFile(cell);
                    RequestRecycle();
                }
                var recycle = Ui.Option("移到回收站…", RecycleHere);
                recycle.InputGestureText = "Delete";
                menu.Items.Add(recycle);
                menu.Opened += (_, _) =>
                {
                    if (!selection.Contains(cell))
                        SelectFile(cell);
                    recycle.Header = selection.Count > 1 ? $"将选中的 {selection.Count} 项移到回收站…" : "移到回收站…";
                };
                menu.PreviewKeyDown += (_, e) =>
                {
                    if (e.Key != Key.Delete || Keyboard.Modifiers != ModifierKeys.None)
                        return;
                    e.Handled = true;
                    if (!e.IsRepeat)
                    {
                        menu.IsOpen = false;
                        RecycleHere();
                    }
                };
            }
            cell.ContextMenu = menu;
            cell.ContextMenuOpening += StyleOnce;
            static void StyleOnce(object sender, ContextMenuEventArgs e)
            {
                var element = (FrameworkElement)sender;
                element.ContextMenuOpening -= StyleOnce;
                if (element.ContextMenu is ContextMenu popup)
                    Flyouts.Style(popup, 260);
            }
            cell.AllowDrop = true;
            cell.Drop += (_, e) => { if (e.Data.GetData("GridDesk.Id") is string id) { act("move", item, id); e.Handled = true; } };
            if (innerCells != null)
                innerCells[item.Id] = cell;
            else
                Ui.Add(grid, cell, index % box.Columns, index / box.Columns);
            index++;
        }
        FrameworkElement contents = box.Inner == null ? grid : box.Inner.Render(innerCells!,
          (key, id) => act("append", new Entry("", key, "", ""), id));
        var scroll = new ScrollViewer { Content = contents, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        scroll.PreviewMouseWheel += (_, args) =>
        {
            if (scroll.ScrollableHeight <= 0 || args.Delta == 0)
                return;
            if (box.Inner != null)
            {
                scroll.ScrollToVerticalOffset(box.Inner.Wheel(scroll.VerticalOffset, args.Delta, scroll.ScrollableHeight));
                args.Handled = true;
                return;
            }
            double row = scroll.VerticalOffset / rowHeight;
            double target = args.Delta < 0 ? Math.Floor(row + .001) + 1 : Math.Ceiling(row - .001) - 1;
            scroll.ScrollToVerticalOffset(Math.Clamp(target * rowHeight, 0, scroll.ScrollableHeight));
            args.Handled = true;
        };
        SlimScroll.Install(scroll, true);
        viewport.Children.Add(scroll);
        if (hasFiles)
        {
            scroll.Margin = new Thickness(5, 0, 2, 0);
            viewport.Children.Add(overlay);
            selection.Attach(this, viewport, overlay, grid, scroll, name);
            name.ToolTip = box.Title + " · 从图标间隙拖动框选，按 Ctrl 逐个增减，Delete 移到回收站";
        }
        if (box.Inner == null)
            surface.Children.Add(Ui.Frame(viewport, 15, Ui.Brush("#14FFFFFF"), "#38FFFFFF"));
        else
            surface.Children.Add(viewport);
        AllowDrop = box.Inner == null;
        Drop += (_, e) => { if (e.Data.GetData("GridDesk.Id") is string id) act("append", new Entry("", box.Title, "", ""), id); };
    }
    internal static Window MakeHint()
    {
        var fill = new Border { CornerRadius = new(21), BorderBrush = Ui.Brush("#F0BCE6FF"), BorderThickness = new(2.5), Background = Ui.Brush("#292F97F4") };
        var rim = Ui.Frame(fill, 22, Brushes.Transparent, "#BA236BC8");
        var hint = new Window
        {
            Title = "GridDesk · 吸附预览",
            WindowStyle = WindowStyle.None,
            ResizeMode = ResizeMode.NoResize,
            AllowsTransparency = true,
            Background = Brushes.Transparent,
            ShowActivated = false,
            ShowInTaskbar = false,
            Focusable = false,
            IsHitTestVisible = false,
            WindowStartupLocation = WindowStartupLocation.Manual,
            Content = rim
        };
        hint.SourceInitialized += (_, _) => Native.PassThrough(new WindowInteropHelper(hint).Handle);
        return hint;
    }
    internal static void MoveHint(Window hint, Rect target)
    {
        hint.Width = target.Width;
        hint.Height = target.Height;
        hint.Left = target.Left;
        hint.Top = target.Top;
        if (!hint.IsVisible)
            hint.Show();
    }
    void DragHeader(FrameworkElement header) => header.MouseLeftButtonDown += (_, e) => BeginMove(e);
    void BeginMove(MouseButtonEventArgs e)
    {
        if (locked || e.LeftButton != MouseButtonState.Pressed)
            return;
        if (Editing?.Invoke() == true)
        {
            act("manage", null, null);
            return;
        }
        var p = new Point(Left, Top);
        Window? ghost = null;
        Func<Rect, Rect>? calculate = null;
        void UpdateHint(object? sender, EventArgs args)
        {
            try
            {
                if ((new Point(Left, Top) - p).Length <= 2)
                {
                    ghost?.Hide();
                    return;
                }
                calculate ??= SnapPreview?.Invoke();
                if (calculate == null)
                    return;
                var target = calculate(new Rect(Left, Top, Width, Height));
                if (target.IsEmpty)
                {
                    ghost?.Hide();
                    return;
                }
                ghost ??= MakeHint();
                MoveHint(ghost, target);
            }
            catch (InvalidOperationException) { ghost?.Hide(); }
        }
        LocationChanged += UpdateHint;
        try
        {
            DragMove();
        }
        catch (InvalidOperationException) { }
        finally { LocationChanged -= UpdateHint; ghost?.Close(); }
        Native.Lower(new WindowInteropHelper(this).Handle);
        if ((new Point(Left, Top) - p).Length > 2)
            act("position", null, Box.Title);
    }
}

internal static partial class Native
{
    internal static void PassThrough(nint handle)
    {
        const int noActivate = 0x08000000, toolWindow = 0x80, transparent = 0x20;
        SetLong(handle, -20, GetLong(handle, -20) | noActivate | toolWindow | transparent);
    }
}
