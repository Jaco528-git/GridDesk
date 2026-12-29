using Microsoft.Win32;
namespace GridDesk;

internal sealed class Host : IDisposable
{
    readonly string settingsFile = Path.Combine(Desktop.Base, "settings.json");
    readonly Forms.NotifyIcon tray = new() { Icon = System.Drawing.Icon.ExtractAssociatedIcon(Environment.ProcessPath!) ?? System.Drawing.SystemIcons.Application, Text = "GridDesk · 管理与切换场景" };
    readonly List<Card> cards = [];
    readonly FileSelection selection = new();
    readonly List<FileSystemWatcher> watchers = [];
    readonly DispatcherTimer debounce = new() { Interval = TimeSpan.FromMilliseconds(1200) }, health = new() { Interval = TimeSpan.FromSeconds(2) }, weather = new() { Interval = TimeSpan.FromMinutes(10) };
    readonly EventWaitHandle stop = new(false, EventResetMode.AutoReset, Desktop.Key + "Stop"), open = new(false, EventResetMode.AutoReset, Desktop.Key + "Open");
    readonly List<RegisteredWaitHandle> handles = [];
    readonly Application app;
    Config config = new(), last = new();
    Entry[] entries = [];
    Manager? manager;
    string weatherText = Forecast.Local;
    bool active, closing, scanning, repeat, allowUndo;
    IntPtr shell;
    string lastGeometry = "", pendingGeometry = "";
    int stableChecks;
    bool manageWidgets = true;
    long nextCheck = Environment.TickCount64 + 180000;
    FileSystemWatcher? downloadWatch;
    void WatchDownloads()
    {
        downloadWatch?.Dispose();
        downloadWatch = null;
        if (!config.IncludeDownloads || !Directory.Exists(Catalog.Downloads))
            return;
        try
        {
            var w = new FileSystemWatcher(Catalog.Downloads) { IncludeSubdirectories = false, NotifyFilter = NotifyFilters.DirectoryName | NotifyFilters.FileName };
            w.Created += Changed;
            w.Renamed += Changed;
            w.Deleted += Changed;
            w.Error += (_, _) => Queue();
            w.EnableRaisingEvents = true;
            downloadWatch = w;
        }
        catch { Desktop.Log("无法监听下载目录"); }
    }
    List<Box> DesktopPlan(Config source, bool applySlots)
    {
        var screen = ScreenMap.Read();
        var widgets = manageWidgets ? WidgetWindows.Current() : [];
        if (manageWidgets && source.WidgetGridVersion < 2)
            WidgetWindows.UpgradeMeter(source, screen, widgets);
        var docks = WidgetWindows.Plan(screen, source.S, manageWidgets ? WidgetWindows.Reserve(source, widgets) : []);
        var plan = LayoutEngine.Plan(source, entries, screen, docks);
        if (applySlots && manageWidgets)
        {
            var measured = WidgetWindows.Place(docks);
            if (measured.Count != docks.Count || measured.Where((v, i) => !WidgetWindows.Same(v.Target, docks[i].Target)).Any())
                plan = LayoutEngine.Plan(source, entries, screen, measured);
            var current = WidgetWindows.Current();
            drag.Watch(screen, current);
            lastGeometry = WidgetWindows.Dragging ? "" : WidgetWindows.Fingerprint(screen, current);
            pendingGeometry = "";
            stableChecks = 0;
        }
        return plan;
    }
    readonly DeskLayer layer;
    readonly WidgetDrag drag;
    void OnDrop(ScreenMap previous, Widget[] changed)
    {
        if (active && !closing && manageWidgets)
            Redraw();
    }
    // Observe both poll-driven and delayed geometry changes *before* planning.
    // A redraw from a desktop file change must not undo an unrecorded drag.
    bool AdoptMoves()
    {
        if (!manageWidgets || config.S.DockMode == "仅避让")
            return false;
        var screen = ScreenMap.Read();
        var running = WidgetWindows.Current();
        var moved = drag.Moved(screen, running);
        if (moved.Length == 0)
            return false;
        var next = Config.Copy(config);
        var slots = WidgetWindows.Reserve(next, running, screen);
        bool accepted = false;
        foreach (var w in moved.OrderBy(w => w.Kind == WidgetWindows.Dida ? 1 : 0))
            accepted |= WidgetWindows.RememberDrop(screen, next.S, slots, w.Handle);
        if (!accepted)
            return false;
        DesktopPlan(next, false);
        config = next;
        allowUndo = false;
        foreach (var w in moved)
            WidgetWindows.AcceptDrag(w);
        if (manager != null && manager.Draft.Scenes.TryGetValue(config.Current, out var scene) && scene.DockMode == next.S.DockMode)
            scene.WidgetCells = Config.Copy(next.S.WidgetCells);
        return true;
    }
    public Host(Application instance)
    {
        app = instance;
        layer = new(cards);
        drag = new(OnDrop);
        app.Deactivated += ClearFiles;
    }
    void ClearFiles(object? sender, EventArgs e)
    {
        if (!confirmingRecycle)
            selection.Clear();
    }
    void OnEvent(WaitHandle ev, Action callback) => handles.Add(ThreadPool.RegisterWaitForSingleObject(ev, (_, _) => app.Dispatcher.BeginInvoke(callback), null, -1, false));
    bool loginSession, pendingLogin;
    int retrySeconds;
    long retryAt;
    void ScheduleLogin()
    {
        if (closing)
            return;
        pendingLogin = true;
        retrySeconds = Math.Min(30, Math.Max(2, retrySeconds * 2));
        retryAt = Environment.TickCount64 + retrySeconds * 1000L;
        tray.Text = "GridDesk · 等待恢复桌面，稍后自动重试";
    }
    void TryLogin()
    {
        if (closing || active || manager != null || scanning || !pendingLogin || Environment.TickCount64 < retryAt)
            return;
        try
        {
            if (Native.GetShellWindow() != IntPtr.Zero && !Desktop.Conflict())
            {
                _ = Desktop.Hidden(); // Shell handle can exist before the folder view is ready.
                if (Apply(config, true, true))
                    return;
            }
        }
        catch (Exception ex) { Desktop.Log("后台恢复 " + ex.Message); }
        ScheduleLogin();
    }
    public async void Start(bool manage, bool login = false)
    {
        loginSession = login;
        OnEvent(stop, Exit);
        OnEvent(open, Manage);
        tray.DoubleClick += (_, _) => Manage();
        Menu();
        tray.Visible = true;
        scanning = true;
        int wait = 1;
        while (!closing)
        {
            try
            {
                var saved = Login.ReadSettings(settingsFile);
                entries = await Catalog.ScanAsync(saved?.Added.ToArray() ?? [], saved?.IncludeDownloads ?? new Config().IncludeDownloads);
                if (closing)
                    return;
                config = saved ?? Config.New(entries);
                break;
            }
            catch (Exception ex)
            {
                Desktop.Log("启动读取失败 " + ex.Message);
                if (!login)
                {
                    Info("加载失败，已保留原桌面。" + ex.Message);
                    Exit();
                    return;
                }
                tray.Text = "GridDesk · 等待配置和应用列表，稍后自动重试";
                await Task.Delay(TimeSpan.FromSeconds(wait));
                wait = Math.Min(30, wait * 2);
            }
        }
        if (closing)
            return;
        scanning = false;
        if (login)
        {
            Login.Prepare(config);
            pendingLogin = true;
            Menu();
            TryLogin();
        }
        else
        {
            if (Desktop.Pending && !Desktop.Conflict())
                try
                {
                    Desktop.Restore();
                }
                catch { Info("上次未完整退出。请先使用恢复入口。"); }
            Menu();
            if (!manage && config.Applied && !Desktop.Conflict())
            {
                if (!Apply(config, true))
                    Manage();
            }
            else
                Manage();
        }
        WatchDownloads();
        health.Tick += (_, _) => Check();
        health.Start();
        debounce.Tick += (_, _) => { debounce.Stop(); Refresh(); };
        weather.Tick += (_, _) => UpdateWeather();
        weather.Start();
        SystemEvents.DisplaySettingsChanged += DisplayChanged;
        foreach (string dir in Catalog.Desktops.Concat(Catalog.Menus))
        {
            try
            {
                var w = new FileSystemWatcher(dir) { IncludeSubdirectories = !Catalog.Desktops.Contains(dir), NotifyFilter = NotifyFilters.DirectoryName | NotifyFilters.FileName };
                w.Created += Changed;
                w.Deleted += Changed;
                w.Renamed += Changed;
                w.Error += (_, _) => Queue();
                w.EnableRaisingEvents = true;
                watchers.Add(w);
            }
            catch { Desktop.Log("目录暂不可监听，保留手动重扫"); }
        }
    }
    void Changed(object sender, FileSystemEventArgs args) => Queue();
    void Queue()
    {
        if (!closing)
            app.Dispatcher.BeginInvoke(() => { debounce.Stop(); debounce.Start(); });
    }
    void DisplayChanged(object? sender, EventArgs e)
    {
        if (!closing)
            app.Dispatcher.BeginInvoke(() => { if (active) { WidgetWindows.Retry(); Redraw(); } });
    }
    void Check()
    {
        if (closing)
            return;
        if (!active)
        {
            TryLogin();
            return;
        }
        if (Environment.TickCount64 >= nextCheck && !scanning && !confirmingRecycle && !drag.Busy)
        {
            nextCheck = Environment.TickCount64 + 180000;
            Refresh();
        }
        if (Native.GetShellWindow() != shell || shell == 0 || Desktop.Conflict())
        {
            Pause(loginSession);
            if (loginSession)
                ScheduleLogin();
            else
                Info("检测到桌面环境变化，已暂停。请确认其他整理程序已退出，再重新应用。");
            return;
        }
        if (manageWidgets && !drag.Busy)
        {
            if (deferredRedraw)
            {
                Redraw();
                return;
            }
            string key = WidgetWindows.Fingerprint(ScreenMap.Read(), WidgetWindows.Current());
            if (key != lastGeometry)
            {
                if (key != pendingGeometry)
                {
                    pendingGeometry = key;
                    stableChecks = 1;
                }
                else if (++stableChecks >= 2)
                    Redraw();
            }
            else
            {
                pendingGeometry = "";
                stableChecks = 0;
            }
        }
        layer.Sync();
    }
    async void UpdateWeather()
    {
        string city = config.City;
        string text = config.Online && config.S.Weather && active ? await Forecast.Read(city) : Forecast.Local;
        if (city != config.City || closing || !active)
            return;
        weatherText = config.Online ? text : Forecast.Local;
        foreach (var c in cards)
        if (c.Weather != null)
        {
            c.Weather.Text = weatherText;
            c.Weather.ToolTip = weatherText + (config.Online ? " · Open-Meteo" : "");
        }
    }
    void Menu()
    {
        var m = new Forms.ContextMenuStrip();
        m.Items.Add("管理桌面…", null, (_, _) => Manage());
        m.Items.Add("待归入  " + config.Inbox(entries), null, (_, _) => { Manage(); manager?.ShowInbox(); });
        if (active)
        {
            foreach (string key in config.Scenes.Keys)
            {
                var mi = new Forms.ToolStripMenuItem(key) { Checked = config.Current == key };
                mi.Click += (_, _) => SceneChange(key);
                m.Items.Add(mi);
            }
            if (allowUndo)
                m.Items.Add("撤销上次隐藏", null, (_, _) => { allowUndo = false; Apply(last); });
            m.Items.Add("暂停并还原桌面", null, (_, _) => Pause());
        }
        else if (config.Applied)
            m.Items.Add("恢复卡片", null, (_, _) => Apply(config));
        if (active)
            m.Items.Add("恢复本场景挂件默认位置", null, (_, _) =>
            {
                if (manager != null)
                {
                    manager.Activate();
                    return;
                }
                var next = Config.Copy(config);
                next.S.WidgetCells.Clear();
                WidgetWindows.Retry();
                allowUndo = false;
                Apply(next);
            });
        m.Items.Add("重新扫描", null, (_, _) => Refresh());
        m.Items.Add("退出并恢复 Windows 桌面", null, (_, _) => Exit());
        var old = tray.ContextMenuStrip;
        tray.ContextMenuStrip = m;
        if (old != null)
            app.Dispatcher.BeginInvoke(() => old.Dispose());
    }
    void Manage()
    {
        if (closing || scanning && entries.Length == 0)
            return;
        if (manager != null)
        {
            manager.WindowState = WindowState.Normal;
            manager.Activate();
            return;
        }
        var w = manager = new Manager(config, entries);
        w.Identify = path => Catalog.Parse(path, false, true);
        w.Quit = Exit;
        w.Rescan = Refresh;
        w.Preview = draft => Preview(draft, w.Items);
        w.Closed += (_, _) => manager = null;
        w.Commit = draft => { if (scanning) { Info("正在核对应用，请稍候再应用。"); return; } var orig = entries; bool changed = draft.IncludeDownloads != config.IncludeDownloads; entries = w.Items.Where(e => draft.IncludeDownloads || !e.IsDownload).ToArray(); allowUndo = false; if (Apply(draft)) { if (changed) { WatchDownloads(); Queue(); } try { Login.Configure(w.AutoRun); } catch (Exception e) { Info("布局已保存，登录设置未更新。" + e.Message); } w.Close(); } else entries = orig; };
        w.Show();
        w.Activate();
    }
    internal static Window BuildPreview(Config draft, Entry[] data, Window? parent)
    {
        var manager = parent;
        var map = ScreenMap.Read();
        var previewDocks = WidgetWindows.Plan(map, draft.S, WidgetWindows.Reserve(draft, WidgetWindows.Current()));
        var layout = LayoutEngine.Plan(draft, data, map, previewDocks);
        var area = map.Other.HasValue ? Rect.Union(map.Primary, map.Other.Value) : map.Primary;
        var canvas = new Canvas { Width = area.Width, Height = area.Height, Background = Ui.Brush("#F3F7FD") };
        void At(FrameworkElement element, Rect r)
        {
            element.Width = r.Width;
            element.Height = r.Height;
            Canvas.SetLeft(element, r.X - area.Left);
            Canvas.SetTop(element, r.Y - area.Top);
            canvas.Children.Add(element);
        }
        foreach (var screen in new[] { map.Primary, map.Other ?? Rect.Empty }.Where(r => !r.IsEmpty))
            At(Ui.Frame(new Grid(), 12, Ui.Grad("#B4D1EE", "#6689AF")), screen);
        foreach (var slot in previewDocks)
        {
            var (rows, cols) = WidgetWindows.Span(slot.Window);
            var dims = slot.Snap ? $"  {rows}×{cols}" : "";
            var label = Ui.Text(slot.Window.Kind + dims + (slot.Window.Handle == 0 ? " · 预留" : ""), 18, "#263744", true);
            label.HorizontalAlignment = HorizontalAlignment.Center;
            At(Ui.Frame(label, 16, Ui.Brush("#DBEAF2")), slot.Occupied);
        }
        var box = new Viewbox { Child = canvas, Stretch = Stretch.Uniform };
        var viewer = new Window { Title = draft.Current + " · 布局预览，关闭后返回选择", Owner = manager, WindowStartupLocation = WindowStartupLocation.CenterOwner, Width = Math.Min(1400, map.Primary.Width * .93), Height = Math.Min(820, map.Primary.Height * .93), Background = Ui.Brush("#F3F7FD"), Content = box };
        foreach (var tile in layout)
        {
            var card = new Card(draft, tile, (_, _, _) => { }, Forecast.Local);
            var surface = (FrameworkElement)card.Content;
            card.Content = null;
            card.Close();
            surface.Width = tile.Bounds.Width;
            surface.Height = tile.Bounds.Height;
            surface.IsHitTestVisible = false;
            Canvas.SetLeft(surface, tile.Bounds.X - area.Left);
            Canvas.SetTop(surface, tile.Bounds.Y - area.Top);
            canvas.Children.Add(surface);
        }
        if (layout.Count == 0)
            canvas.Children.Add(Light.T("   此场景没有可见卡片，可通过托盘切换", 24));
        return viewer;
    }
    void Preview(Config draft, Entry[] data)
    {
        try
        {
            BuildPreview(draft, data, manager).ShowDialog();
        }
        catch (Exception e) { Info(e.Message); }
    }
    async void Refresh()
    {
        if (closing)
            return;
        if (scanning)
        {
            repeat = true;
            return;
        }
        scanning = true;
        try
        {
            var data = await Catalog.ScanAsync(config.Added.Concat(manager?.Draft.Added ?? []).Distinct().ToArray(), config.IncludeDownloads);
            if (closing)
                return;
            entries = data.Where(e => config.Added.Contains(e.Path) || manager == null || !manager.Draft.Added.Contains(e.Path)).ToArray();
            if (manager != null && !manager.Items.SequenceEqual(data))
                manager.UpdateItems(data);
            Menu();
            if (active)
                Redraw();
        }
        catch (Exception e) { Desktop.Log(e.ToString()); if (!loginSession || manager != null) Info("刷新没有完成，保留原有设置。"); }
        finally { scanning = false; if (repeat) { repeat = false; Queue(); } }
    }
    bool Apply(Config next, bool save = true, bool quiet = false)
    {
        try
        {
            if (Desktop.Conflict())
                throw new Exception("请先退出其他桌面整理软件，再应用GridDesk。当前可以预览。");
            var layout = DesktopPlan(next, false);
            if (next.City != config.City || !next.Online)
                weatherText = Forecast.Local;
            if (!active)
            {
                shell = Native.GetShellWindow();
                Desktop.Enter();
                active = true;
            }
            var previous = config;
            try
            {
                config = next;
                layout = DesktopPlan(next, true);
                Render(layout);
                if (save)
                    next.Save(settingsFile);
            }
            catch { config = previous; throw; }
            pendingLogin = false;
            retrySeconds = 0;
            tray.Text = "GridDesk · 管理与切换场景";
            Menu();
            UpdateWeather();
            return true;
        }
        catch (Exception e) { Desktop.Log(e.ToString()); Pause(quiet); if (!quiet) Info("已停止应用。" + e.Message); return false; }
    }
    Func<Rect, Rect>? PrepareSnap(string title)
    {
        if (!active || manager != null || closing)
            return null;
        var copy = Config.Copy(config);
        var map = ScreenMap.Read();
        var items = entries;
        var docks = WidgetWindows.Plan(map, copy.S, WidgetWindows.Reserve(copy, WidgetWindows.Current(), map));
        return rect =>
        {
            LayoutEngine.Drop(copy.S, map, title, rect);
            return LayoutEngine.Plan(copy, items, map, docks).FirstOrDefault(b => b.Title == title)?.Bounds ?? Rect.Empty;
        };
    }
    void Render(List<Box> layout)
    {
        var old = cards.ToList();
        foreach (var tile in layout)
        {
            var existing = old.Find(card => card.Same(tile, config));
            if (existing != null)
            {
                old.Remove(existing);
                continue;
            }
            Card? w = null;
            w = new Card(config, tile, (op, e, key) => app.Dispatcher.BeginInvoke(() => { if (cards.Contains(w!)) ActionFor(w!, op, e, key); }), weatherText, selection);
            w.RecycleSelection = batch => app.Dispatcher.BeginInvoke(() => { if (cards.Contains(w)) RecycleFiles(w, batch); });
            w.SnapPreview = () => PrepareSnap(tile.Title);
            w.Editing = () => manager != null;
            cards.Add(w);
            w.Show();
            Native.Lower(new WindowInteropHelper(w).Handle);
        }
        foreach (var w in old)
        {
            cards.Remove(w);
            w.Close();
        }
        layer.Pulse();
    }
    bool deferredRedraw;
    void Redraw()
    {
        try
        {
            if (manageWidgets && drag.Busy)
            {
                deferredRedraw = true;
                return;
            }
            deferredRedraw = false;
            bool accepted = AdoptMoves();
            string before = JsonSerializer.Serialize(config.WidgetSizes);
            Render(DesktopPlan(config, true));
            if (active && (accepted || before != JsonSerializer.Serialize(config.WidgetSizes)))
                config.Save(settingsFile);
        }
        catch (Exception e) { Desktop.Log(e.ToString()); Pause(loginSession); if (loginSession) ScheduleLogin(); else Info(e.Message); }
    }
    void SceneChange(string key)
    {
        if (manager != null)
        {
            manager.Activate();
            Info("请先应用或取消管理窗口中的修改。");
            return;
        }
        var next = Config.Copy(config);
        next.Current = key;
        allowUndo = false;
        Apply(next);
    }
    bool confirmingRecycle;
    void RecycleFiles(Card card, Entry[] batch)
    {
        bool Available() => !closing && active && cards.Contains(card) && batch.All(e => Recycle.Eligible(e) && entries.Contains(e) && cards.Any(w => w.Box.Items.Contains(e)));
        if (confirmingRecycle || batch.Length == 0 || !Available())
            return;
        confirmingRecycle = true;
        try
        {
            var completed = Recycle.Request(batch, new WindowInteropHelper(card).Handle, () =>
             RecyclePrompt.ShowFor(card, batch) && Available());
            if (completed.Length == 0)
                return;
            selection.Clear();
            var ids = completed.Select(f => f.Id).ToHashSet();
            entries = entries.Where(x => !ids.Contains(x.Id)).ToArray();
            manager?.UpdateItems(entries);
            Redraw();
            Queue();
            if (completed.Length < batch.Length)
            {
                var left = batch.Where(x => !ids.Contains(x.Id)).Select(x => x.Name).ToArray();
                Info($"已移到回收站 {completed.Length} 个文件。以下 {left.Length} 个未确认成功，请核对。\n" + string.Join("\n", left.Take(8)) + (left.Length > 8 ? "\n…" : ""));
            }
        }
        catch (Exception ex) { Queue(); Info("移到回收站时出现问题。\n" + ex.Message); }
        finally { confirmingRecycle = false; }
    }
    void ActionFor(Card card, string op, Entry? e, string? key)
    {
        try
        {
            if (op == "exit")
            {
                Exit();
                return;
            }
            if (op == "manage")
            {
                Manage();
                return;
            }
            if (op == "inbox")
            {
                Manage();
                manager?.ShowInbox();
                return;
            }
            if (op == "scene")
            {
                SceneChange(key!);
                return;
            }
            if (op == "open" || op == "folder" || op == "copy")
            {
                if (e == null)
                    return;
                if (op == "copy")
                {
                    Clipboard.SetText(e.Path);
                    return;
                }
                if (op == "folder" || e.Path.StartsWith("shell:"))
                {
                    var start = new ProcessStartInfo(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Windows), "explorer.exe")) { UseShellExecute = false };
                    if (op == "folder")
                        start.Arguments = "/select,\"" + e.Path + "\"";
                    else
                        start.ArgumentList.Add(e.Path);
                    Process.Start(start);
                }
                else
                    Process.Start(new ProcessStartInfo(e.Path) { UseShellExecute = true, WorkingDirectory = Path.GetDirectoryName(e.Path)! });
                return;
            }
            if (manager != null)
            {
                Redraw();
                manager.Activate();
                return;
            }
            var next = Config.Copy(config);
            var s = next.S;
            allowUndo = false;
            var map = ScreenMap.Read();
            var positions = s.Pins(map.Profile);
            switch (op)
            {
                case "size":
                    s.CardSizes[card.Box.Title] = key!;
                    break;
                case "badge":
                    Badges.Choose(next, card.Box.Title, key);
                    break;
                case "position":
                    var r = WidgetWindows.Area(new WindowInteropHelper(card).Handle);
                    if (r.IsEmpty)
                        return;
                    var target = PrepareSnap(key!)?.Invoke(r) ?? Rect.Empty;
                    if (target.IsEmpty)
                    {
                        Redraw();
                        return;
                    }
                    LayoutEngine.Drop(s, map, key!, target);
                    break;
                case "main":
                case "other":
                    if (op == "other" && !map.Other.HasValue)
                        return;
                    if (op == "other")
                        s.Dual = true;
                    positions[key!] = new Pin(op == "main" ? "主屏" : "副屏");
                    break;
                case "auto":
                    positions.Remove(key!);
                    break;
                case "pin":
                    bool was = positions.GetValueOrDefault(key!)?.Locked == true;
                    positions[key!] = LayoutEngine.Position(map, card.Box.Bounds, !was);
                    break;
                case "move":
                case "append":
                    var from = entries.FirstOrDefault(x => x.Id == key);
                    if (from == null || e == null || from.Id == e.Id)
                        return;
                    var dest = op == "append" ? e.Name : next.CardGroup(e);
                    bool nested = s.Nested(card.Box.Title);
                    if (nested && op == "move" && card.Box.Inner?.Framed(e) != true)
                        dest = card.Box.Title;
                    bool reorder = nested && dest == next.Category(from);
                    if (!reorder && dest != next.CardGroup(from) && MessageBox.Show("将此项目在所有场景的分类改为“" + dest + "”？文件位置不变。", "更改分类", MessageBoxButton.OKCancel) != MessageBoxResult.OK)
                        return;
                    next.Move(from, dest, op == "append" ? null : e.Id, entries);
                    break;
                case "reset":
                    s.ResetPins(map.Profile);
                    break;
                case "hide":
                    last = config;
                    allowUndo = true;
                    s.Set(e!, false);
                    break;
                case "mute":
                    last = config;
                    allowUndo = true;
                    s.Muted.Add(key!);
                    break;
                default:
                    return;
            }
            Apply(next);
        }
        catch (Exception error) { if (op == "position") Redraw(); Info(error.Message); }
    }
    void Info(string msg)
    {
        if (!closing)
            MessageBox.Show(msg, "GridDesk");
    }
    void Pause(bool quiet = false)
    {
        pendingLogin = false;
        drag.Stop();
        deferredRedraw = false;
        foreach (var c in cards.ToArray())
            c.Close();
        cards.Clear();
        try
        {
            if (active && !Desktop.Restore())
                throw new Exception("请使用独立恢复入口。");
        }
        catch (Exception e) { Desktop.Log(e.ToString()); if (!quiet && !closing) Info("原生桌面恢复尚未确认，请退出并运行恢复入口。"); }
        if (active && manageWidgets)
            try
            {
                WidgetWindows.Restore();
            }
            catch (Exception e) { Desktop.Log(e.Message); }
        active = false;
        if (!closing)
            Menu();
    }

    public void Exit()
    {
        if (closing)
            return;
        closing = true;
        Pause();
        app.Shutdown();
    }
    public void Dispose()
    {
        closing = true;
        app.Deactivated -= ClearFiles;
        drag.Dispose();
        layer.Dispose();
        SystemEvents.DisplaySettingsChanged -= DisplayChanged;
        health.Stop();
        weather.Stop();
        debounce.Stop();
        downloadWatch?.Dispose();
        foreach (var w in watchers)
            w.Dispose();
        foreach (var h in handles)
            h.Unregister(null);
        Pause();
        tray.Visible = false;
        tray.Dispose();
        stop.Dispose();
        open.Dispose();
    }
}
