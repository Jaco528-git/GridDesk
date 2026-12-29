using System.IO;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using GridDesk;

internal static class Checks
{
    private static int passed;

    private static void Verify(bool condition, string label)
    {
        if (!condition)
            throw new Exception(label);
        Console.WriteLine($"PASS  {label}");
        passed++;
    }

    [STAThread]
    private static void Main(string[] args)
    {
        foreach (var ext in new[] { "md", "docx", "PDF", "html", "pptx", "xlsx" })
            Verify(Catalog.FileGroup("example." + ext) == "文档", "document ." + ext);

        var config = Config.New([]);
        Verify(!config.IncludeDownloads && !config.Online && config.S.DockMode == "仅避让", "optional integrations off");
        foreach (var (name, category, section) in new[] {
            ("腾讯会议", "社交通讯", "工作与会议"), ("KOOK", "社交通讯", "游戏语音"),
            ("LM Studio", "AI 助手", "本地模型"), ("CC Switch", "AI 助手", "插件与配套工具"),
            ("YouTube", "影音娱乐", "视频"), ("QQ音乐", "影音娱乐", "音乐与音频") })
        {
            var e = new Entry(name, name, "", Selection.Classify(name, ""));
            Verify(e.Group == category && Sections.Sub(config, e) == section, name);
        }

        var doc = new Entry("f", "demo.md", "", "文档", true);
        var downloaded = doc with
        {
            Id = "d",
            IsDownload = true
        };
        var app = new Entry("new", "Example", "", "待分类");
        Entry[] list = [doc, downloaded, app];
        Verify(config.Visible(list).Single().Single() == doc, "unreviewed applications excluded");
        config.IncludeDownloads = true;
        Verify(config.Visible(list).Count() == 2 && config.Inbox(list) == 1, "downloads grouped separately");
        config.Current = "娱乐";
        Verify(!config.Visible(list).Any(), "scene isolation");
        config.Current = "日常";
        var screen = new ScreenMap(new Rect(0, 0, 1920, 1032), new Rect(-800, 0, 800, 1232));
        var boxes = LayoutEngine.Plan(config, list, screen, []);
        Verify(boxes.All(b => !boxes.Any(x => x != b && x.Bounds.IntersectsWith(b.Bounds))), "no overlap");
        Verify(boxes.Where(x => x.Title.StartsWith("下载") || x.Title == "@inbox")
            .All(x => screen.IsOther(x.Bounds)), "downloads prefer left monitor");
        Verify(!Card.OpenClick(doc, 1) && Card.OpenClick(doc, 2) && Card.OpenClick(app, 1), "file selection");
        Verify(!Card.OpenClick(doc with
        {
            IsFolder = true
        }, 1), "folder selection");
        Verify(new RecycleGuard(() => true).PreDeleteItem(0, 0) < 0, "refuse non-recyclable operation");
        foreach (string ext in new[] { "exe", "MSI", "msix", "appx", "msixbundle", "appxbundle", "com", "msp", "appinstaller" })
            Verify(Catalog.FileGroup("Setup." + ext) == "安装包", "package ." + ext);

        var installer = new Entry("file:demo", "Setup.exe",
            Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), "Setup.exe"), "安装包", IsFile: true);
        var package = installer with { Id = "file:second", Name = "Demo.msi", Path = Path.Combine(Catalog.Downloads, "Demo.msi"), IsDownload = true };
        Entry[] packages = [installer, package];
        Verify(config.DesktopGroups(packages).Single().Count() == 2 && config.Inbox(packages) == 0, "one package card, no installer review");
        Verify(!Card.OpenClick(installer, 1) && Card.OpenClick(installer, 2), "select before running installer");
        Verify(Recycle.Eligible(installer) && !Recycle.Eligible(installer with { IsFile = false, Id = "app:demo" }), "protect app entries");
        Verify(screen.IsOther(LayoutEngine.Plan(config, packages, screen, []).Single(x => x.Title == "安装包").Bounds), "package card prefers left screen");
        config.IncludeDownloads = false;
        Verify(config.DesktopGroups(packages).Single().Count() == 1, "download directory opt-in");
        config.Current = "娱乐";
        Verify(!config.DesktopGroups(packages).Any(), "entertainment packages opt-in");

        var ai = new[] { "ChatGPT", "Claude", "WorkBuddy", "ZCode", "LM Studio", "Cockpit Tools" }
            .Select(n => new Entry(n, n, "", "AI 助手")).ToArray();
        var grouped = Config.New(ai);
        foreach (var item in ai)
            grouped.S.Set(item, true);
        Box Parent() => LayoutEngine.Plan(grouped, ai, screen, []).Single(x => x.Title == "AI 助手");
        var inner = Parent().Inner;
        Verify(inner?.Count == 2 && !inner.Framed(ai[4]) && !inner.Framed(ai[5]), "two panels and two unboxed apps");
        grouped.S.Set(ai[0], false);
        Verify(Parent().Inner == null, "five items stay flat");
        grouped.S.Set(ai[0], true);
        grouped.S.Present("AI 助手", "图标平铺");
        Verify(Parent().Inner == null && grouped.Scenes["娱乐"].Nested("AI 助手"), "independent presentation");
        Verify(Sections.Sub(grouped, new Entry("office", "Microsoft Outlook", "", "日常办公")) == "Office", "Office category");
        string? chosen = null;
        config.Current = "娱乐";
        var scenes = Flyouts.Scenes(config, key => chosen = key);
        var options = scenes.Items.OfType<MenuItem>().ToArray();
        Verify(options.Single(item => item.IsChecked).Header.Equals("娱乐"), "current scene highlighted");
        options.Single(item => item.Header.Equals("日常")).RaiseEvent(new RoutedEventArgs(MenuItem.ClickEvent));
        Verify(chosen == "日常", "scene callback");
        var card = new Card(config, new Box("文档", [doc], 50, 2, new Rect(0, 0, 200, 160)),
            (action, _, value) => chosen = action + "/" + value, "晴");
        var header = (Grid)((DockPanel)((Border)card.Content).Child).Children[0];
        var actions = header.ContextMenu!.Items.OfType<MenuItem>().ToDictionary(item => (string)item.Header);
        var sizes = actions["卡片大小"].Items.OfType<MenuItem>().ToArray();
        Verify(actions.Count == 8 && actions["位置与显示器"].Items.Count == 3, "card menu actions");
        Verify(sizes.Length == 5 && sizes.Single(item => item.IsChecked).Header.Equals("自动"), "size menu");
        sizes.Single(item => item.Header.Equals("紧凑")).RaiseEvent(new RoutedEventArgs(MenuItem.ClickEvent));
        Verify(chosen == "size/紧凑", "resize callback");
        card.Close();
        Console.WriteLine($"{passed} checks passed.");
        if (args.Contains("--preview"))
            Preview();
    }

    // Only synthetic items. Render controls offscreen without starting the desktop host.
    private static void Preview()
    {
        AppContext.SetSwitch("Switch.System.Windows.Media.ShouldRenderEvenWhenNoDisplayDevicesAreAvailable", true);
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        var cfg = Config.New([]);
        var bg = new LinearGradientBrush(Color.FromRgb(29, 63, 91), Color.FromRgb(79, 108, 126), 37);
        bg.GradientStops.Add(new GradientStop(Color.FromRgb(46, 98, 119), .34));
        bg.GradientStops.Add(new GradientStop(Color.FromRgb(117, 121, 157), .74));
        var canvas = new Canvas { Width = 868, Height = 446, Background = bg };
        void Place(string title, int x, int y, int width, int height, int columns, params string[] names)
        {
            Entry[] data = names.Select((name, i) => new Entry(i.ToString(), name, "", title, true,
                IsFolder: title == "文件夹", IsDownload: true)).ToArray();
            var card = new Card(cfg, new Box(title, data, 50, columns, new Rect(x, y, width, height), 2,
                title == "@inbox" ? 3 : 0), (_, _, _) => { }, "晴  21°");
            var body = (FrameworkElement)card.Content;
            card.Content = null;
            card.Close();
            body.Width = width;
            body.Height = height;
            Canvas.SetLeft(body, x);
            Canvas.SetTop(body, y);
            canvas.Children.Add(body);
        }
        Place("@weather", 36, 36, 391, 64, 1);
        Place("文件夹", 36, 114, 391, 298, 4, "旅行计划", "读书笔记", "项目素材", "工作文档", "设计草图", "学习资料", "共享文件", "收件箱");
        Place("@inbox", 441, 36, 391, 64, 1);
        Place("文档", 441, 114, 391, 142, 4, "读书笔记.md", "进度表.xlsx", "项目介绍.pdf", "周五分享.pptx");
        Place("图片", 441, 270, 188, 142, 2, "海边.jpg", "山谷.png");
        Place("压缩包", 643, 270, 189, 142, 2, "图标.zip", "字体.7z");
        canvas.Measure(new Size(canvas.Width, canvas.Height));
        canvas.Arrange(new Rect(0, 0, canvas.Width, canvas.Height));
        canvas.UpdateLayout();
        var bmp = new RenderTargetBitmap(1736, 892, 192, 192, PixelFormats.Pbgra32);
        bmp.Render(canvas);
        var encoder = new PngBitmapEncoder();
        encoder.Frames.Add(BitmapFrame.Create(bmp));
        Directory.CreateDirectory("docs");
        using var stream = File.Create("docs/desktop.png");
        encoder.Save(stream);
        app.Shutdown();
    }
}
