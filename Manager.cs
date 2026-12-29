namespace GridDesk;

internal sealed partial class Manager : Window
{
    public Config Draft;
    public Entry[] Items;
    readonly ComboBox dockMode = new(), loginScene = new(); readonly CheckBox twoScreens = new(), autorun = new(), downloads = new();
    public bool AutoRun => autorun.IsChecked == true;
    readonly ComboBox scenes = new(), filters = new(), categories = new(), rule = new(), layout = new(), city = new();
    readonly CheckBox weather = new(), glass = new(), online = new();
    readonly Slider size = new() { Minimum = 32, Maximum = 64, TickFrequency = 2, IsSnapToTickEnabled = true }, opacity = new() { Minimum = 35, Maximum = 93 };
    readonly TextBox search = new();
    readonly TextBlock summary = Ui.Text("", 13, "#BAD3F2");
    readonly ListBox rows = new() { BorderThickness = new(0), Background = Brushes.Transparent, HorizontalContentAlignment = HorizontalAlignment.Stretch };

    bool loading;
    public Action<Config>? Commit;
    public Action<Config>? Preview;
    public Action? Quit;
    public Action? Rescan;
    public Func<string, Entry?>? Identify;
    public Manager(Config cfg, Entry[] items)
    {
        Draft = Config.Copy(cfg);
        Items = items;
        BuildShell(cfg);
        search.TextChanged += (_, _) => { resetScroll = true; hintSearch.Visibility = search.Text.Length == 0 ? Visibility.Visible : Visibility.Collapsed; RefreshRows(); };
        scenes.SelectionChanged += (_, _) => { if (!loading && scenes.SelectedItem is string key) { Draft.Current = key; RefreshAll(); } };
        filters.SelectionChanged += (_, _) => { resetScroll = true; RefreshRows(); };
        categories.SelectionChanged += (_, _) => { resetScroll = true; RefreshRows(); };
        rule.SelectionChanged += (_, _) => { if (!loading && rule.SelectedItem is string r) { Draft.S.FileRule = r; RefreshRows(); } };
        layout.SelectionChanged += (_, _) => { if (!loading && layout.SelectedItem is string k) { Draft.S.Layout = k; Draft.S.ResetPins(ScreenMap.Read().Profile); } };
        downloads.Click += (_, _) => { Draft.IncludeDownloads = downloads.IsChecked == true; RefreshRows(); };
        twoScreens.Click += (_, _) => Draft.S.Dual = twoScreens.IsChecked == true;
        loginScene.SelectionChanged += (_, _) => { if (!loading && loginScene.SelectedIndex >= 0) Draft.LoginScene = loginScene.SelectedIndex == 0 ? "" : (string)loginScene.SelectedItem; };
        dockMode.SelectionChanged += (_, _) => { if (!loading && dockMode.SelectedItem is string k && k != Draft.S.DockMode) { Remember(); Draft.S.DockMode = k; Draft.S.WidgetCells.Clear(); } };
        weather.Click += (_, _) => Draft.S.Weather = weather.IsChecked == true;
        glass.Click += (_, _) => Draft.Glass = glass.IsChecked == true;
        online.Click += (_, _) => Draft.Online = online.IsChecked == true;
        city.AddHandler(TextBox.TextChangedEvent, new TextChangedEventHandler((_, _) => { if (!loading) Draft.City = city.Text.Trim(); }));
        size.ValueChanged += (_, _) => { if (!loading) Draft.Size = (int)size.Value; };
        opacity.ValueChanged += (_, _) => { if (!loading) Draft.Opacity = (int)opacity.Value; };
        RefreshAll();
    }
    void RefreshAll()
    {
        loading = true;
        scenes.ItemsSource = Draft.Scenes.Keys.ToArray();
        scenes.SelectedItem = Draft.Current;
        loginScene.ItemsSource = new[] { "上次使用的场景" }.Concat(Draft.Scenes.Keys).ToArray();
        if (string.IsNullOrEmpty(Draft.LoginScene) || !Draft.Scenes.ContainsKey(Draft.LoginScene))
            Draft.LoginScene = "";
        loginScene.SelectedIndex = Array.IndexOf(Draft.Scenes.Keys.ToArray(), Draft.LoginScene) + 1;
        downloads.IsChecked = Draft.IncludeDownloads;
        twoScreens.IsChecked = Draft.S.Dual;
        dockMode.SelectedItem = Draft.S.DockMode;
        rule.SelectedItem = Draft.S.FileRule;
        layout.SelectedItem = Draft.S.Layout;
        weather.IsChecked = Draft.S.Weather;
        glass.IsChecked = Draft.Glass;
        online.IsChecked = Draft.Online;
        size.Value = Draft.Size;
        opacity.Value = Draft.Opacity;
        city.Text = Draft.City;
        string current = categories.SelectedItem as string ?? "全部分类";
        categories.ItemsSource = new[] { "全部分类" }.Concat(Config.Groups).Concat(Draft.Categories.Values).Distinct().ToArray();
        categories.SelectedItem = current;
        if (categories.SelectedIndex < 0)
            categories.SelectedIndex = 0;
        loading = false;
        SceneRail();
        RefreshRows();
    }
    bool Seen(Entry item) => item.IsFile || Draft.Reviewed.Contains(item.Id);
    bool Shows(Entry e) => Draft.Shows(e);
    void ChoosePresentation(Button owner, string cat)
    {
        var popup = new ContextMenu();
        foreach (var (label, hint) in new[] { ("框内分组", "满 6 项按需分"), ("独立卡片", "分别拖动"), ("图标平铺", "不分小框") })
        {
            var option = Ui.Option(label, () => { Remember(); Draft.S.Present(cat, label); RefreshRows(); });
            option.IsChecked = Draft.S.Presentation(cat) == label;
            option.InputGestureText = hint;
            popup.Items.Add(option);
        }
        Flyouts.Style(popup, 234);
        Flyouts.Open(popup, owner);
    }
    void ToggleMute(string key)
    {
        Remember();
        if (!Draft.S.Muted.Remove(key))
            Draft.S.Muted.Add(key);
        RefreshRows();
    }
    IEnumerable<Entry> Filtered() => Items.Where(e => (categories.SelectedIndex <= 0 || Draft.Category(e) == (string)categories.SelectedItem)
     && (Sections.SearchText(Draft, e) + (e.IsDownload ? " 下载" : "")).Contains(search.Text.Trim(), StringComparison.OrdinalIgnoreCase)
     && (filters.SelectedIndex switch
     {
         1 => Shows(e),
         2 => Seen(e) && !Shows(e),
         3 => !Seen(e),
         4 => Selection.Unclear(Draft, e),
         _ => true
     }));
    void Change(Entry e, bool value)
    {
        if (!e.IsFile)
            Draft.Reviewed.Add(e.Id);
        Draft.S.Set(e, value);
    }
    void Batch(bool value)
    {
        Remember();
        foreach (var e in Filtered().ToList())
        if (!Draft.IsMuted(e))
            Change(e, value);
        RefreshRows();
    }
    void Count() => RefreshCounts();
    public void UpdateItems(Entry[] next)
    {
        Items = next;
        RefreshRows();
    }
    bool resetScroll;
    string scope = "";
    readonly HashSet<string> temporaryFolds = [];
    bool FocusedFilter => search.Text.Trim().Length != 0 || categories.SelectedIndex > 0 || filters.SelectedIndex is 3 or 4;
    bool IsOpen(string key, bool child = false) => FocusedFilter ? !temporaryFolds.Contains(key) : child ? !Draft.FoldedSubs.Contains(key) : Draft.Expanded.Contains(key);
    void Fold(string key, bool child = false)
    {
        var set = FocusedFilter ? temporaryFolds : child ? Draft.FoldedSubs : Draft.Expanded;
        if (!set.Add(key))
            set.Remove(key);
        RefreshRows();
    }
    void ExpandList(bool expand)
    {
        foreach (var g in Filtered().GroupBy(Draft.Category))
        {
            if (FocusedFilter)
            {
                if (expand)
                    temporaryFolds.Remove(g.Key);
                else
                    temporaryFolds.Add(g.Key);
            }
            else if (expand)
                Draft.Expanded.Add(g.Key);
            else
                Draft.Expanded.Remove(g.Key);
        }
        if (expand)
        {
            Draft.FoldedSubs.Clear();
            temporaryFolds.Clear();
        }
        resetScroll = true;
        RefreshRows();
    }
    internal void ShowInbox()
    {
        ShowSection(false);
        loading = true;
        search.Clear();
        categories.SelectedIndex = 0;
        filters.SelectedIndex = 3;
        loading = false;
        resetScroll = true;
        RefreshRows();
    }
    void RefreshRows()
    {
        if (loading)
            return;
        double offset = 0;
        if (VisualTreeHelper.GetChildrenCount(rows) > 0 && VisualTreeHelper.GetChild(rows, 0) is Border old && old.Child is ScrollViewer sv)
            offset = sv.VerticalOffset;
        var currentScope = Draft.Current + "|" + filters.SelectedIndex + "|" + categories.SelectedIndex + "|" + search.Text;
        if (scope != currentScope)
        {
            scope = currentScope;
            temporaryFolds.Clear();
            resetScroll = true;
        }
        if (resetScroll)
        {
            offset = 0;
            resetScroll = false;
        }
        rows.Items.Clear();
        Count();
        if (filters.SelectedIndex == 3)
        {
            var help = Light.T("勾选后会移出待归入。未选分类的会显示在「待分类」卡片。点「应用到桌面」保存。安装包在「安装包」卡片中管理。", 12, Light.Blue);
            help.TextWrapping = TextWrapping.Wrap;
            help.Margin = new(12, 10, 8, 10);
            rows.Items.Add(help);
        }
        foreach (var group in Filtered().GroupBy(Draft.Category).OrderBy(g => Array.IndexOf(Config.Groups, g.Key)))
        {
            string cat = group.Key;
            bool mute = Draft.S.Muted.Contains(cat);
            bool canSplit = Sections.CanSplit(cat), split = canSplit && Draft.S.SplitGroups.Contains(cat);
            var head = Ui.GridOf(0, canSplit ? 116 : 1, 102);
            head.Margin = new(9, 5, 6, 3);
            var top = new StackPanel { Orientation = Orientation.Horizontal };
            bool open = IsOpen(cat);
            var fold = Light.B("", () => Fold(cat));
            fold.HorizontalContentAlignment = HorizontalAlignment.Stretch;
            fold.Padding = new(2, 3, 2, 3);
            fold.Margin = new(0);
            fold.ToolTip = open ? "折叠分类" : "展开分类";
            System.Windows.Automation.AutomationProperties.SetName(fold, cat);
            var chev = Ui.Glyph(open ? "\uE70D" : "\uE76C", 12, Light.Dim);
            chev.Margin = new(0, 0, 10, 0);
            top.Children.Add(chev);
            var icon = Light.B("", () => { });
            icon.Padding = new(1);
            icon.Margin = new(0, 0, 7, 0);
            icon.ToolTip = "更换分类图标";
            icon.Content = Badges.Make(Draft, cat, 22);
            icon.Click += (_, _) => Badges.Pick(icon, Draft, cat, k => { Remember(); Badges.Choose(Draft, cat, k); RefreshRows(); });
            System.Windows.Automation.AutomationProperties.SetName(icon, cat + " · 更换图标");
            top.Children.Add(Light.T(cat, 14, Light.Ink, true));
            var num = Light.T(group.Count().ToString(), 12, Light.Muted);
            num.Margin = new(8, 0, 0, 0);
            top.Children.Add(num);
            var shown = Light.T("已展示 " + group.Count(Shows), 12, Light.Dim);
            shown.Margin = new(16, 0, 2, 0);
            top.Children.Add(shown);
            var inner = Ui.GridOf(35, 0);
            Ui.Add(inner, icon);
            fold.Content = top;
            Ui.Add(inner, fold, 1);
            Ui.Add(head, inner);
            icon.ToolTip = "更换分类图标";
            if (canSplit)
            {
                var divide = Light.B(Draft.S.Presentation(cat) + "  ▾", () => { }, "", "tint");
                divide.Click += (_, _) => ChoosePresentation(divide, cat);
                divide.FontSize = 12;
                divide.Padding = new(5);
                divide.ToolTip = "框内分组至少显示 6 项，且至少两组各有 2 项。单项直接平铺。";
                Ui.Add(head, divide, 1);
            }
            var toggle = Light.B(mute ? "恢复整组" : "隐藏整组", () => ToggleMute(cat), mute ? "\uE7B3" : "\uED1A");
            toggle.Padding = new(5);
            Ui.Add(head, toggle, 2);
            var band = Ui.Frame(head, 8, Ui.Brush("#F1F5FB"), "#00FFFFFF");
            band.Margin = new(1, 4, 2, 2);
            rows.Items.Add(band);
            if (!open)
                continue;
            foreach (var section in group.GroupBy(x => Sections.Sub(Draft, x)).OrderBy(g => g.Key == "其他").ThenBy(g => g.Key))
            {
                if (section.Key.Length > 0)
                {
                    var key = cat + "/" + section.Key;
                    bool visible = IsOpen(key, true);
                    var sub = Light.B(section.Key + "   " + section.Count(), () => Fold(key, true), visible ? "\uE70D" : "\uE76C");
                    sub.Margin = new(29, 1, 5, 0);
                    sub.HorizontalContentAlignment = HorizontalAlignment.Left;
                    sub.Padding = new(9, 6, 8, 6);
                    sub.ToolTip = visible ? "折叠子分类" : "展开子分类";
                    var cardKey = Draft.CardGroup(section.First());
                    if (cardKey != cat && (split || Draft.S.Muted.Contains(cardKey)))
                    {
                        var subLine = Ui.GridOf(0, 102);
                        Ui.Add(subLine, sub);
                        bool hidden = Draft.S.Muted.Contains(cardKey);
                        var restore = Light.B(hidden ? "恢复此组" : "隐藏此组", () => ToggleMute(cardKey));
                        restore.FontSize = 12;
                        restore.Padding = new(4);
                        restore.IsEnabled = !mute;
                        Ui.Add(subLine, restore, 1);
                        rows.Items.Add(subLine);
                    }
                    else
                        rows.Items.Add(sub);
                    if (!visible)
                        continue;
                }
                foreach (var item in section.OrderByDescending(x => x.Modified).ThenBy(x => x.Name))
                {
                    bool hiddenHere = Draft.IsMuted(item);
                    var row = Ui.GridOf(38, 45, 0, 106, 134);
                    row.Margin = new(3, 0, 9, 0);
                    row.Height = 46;
                    row.Opacity = hiddenHere ? .58 : 1;
                    var check = Light.Check();
                    check.IsChecked = Draft.S.Show(item);
                    check.IsEnabled = !hiddenHere;
                    check.ToolTip = hiddenHere ? "先恢复此卡或整组，再修改勾选" : Selection.Unclear(Draft, item) ? "先放进待分类卡片，稍后可以再选分类" : "在当前场景展示";
                    ToolTipService.SetShowOnDisabled(check, true);
                    System.Windows.Automation.AutomationProperties.SetName(check, item.Name);
                    void SelectItem(bool value)
                    {
                        bool incoming = !Seen(item) && filters.SelectedIndex == 3;
                        Remember();
                        Change(item, value);
                        RefreshRows();
                        if (incoming)
                            summary.Text = value ? "已勾选 → " + Draft.CardGroup(item) + "，应用到桌面后生效" : "已暂不展示";
                    }
                    check.Checked += (_, _) => SelectItem(true);
                    check.Unchecked += (_, _) => SelectItem(false);
                    Ui.Add(row, check);
                    var title = Light.T(item.Name, 14);
                    title.Margin = new(5, 0, 4, 0);
                    title.ToolTip = item.Path;
                    title.Cursor = Cursors.Hand;
                    title.MouseLeftButtonDown += (_, _) => { if (check.IsEnabled) SelectItem(!Draft.S.Show(item)); };
                    var art = new Border { Width = 29, Height = 29 };
                    art.Loaded += (_, _) => { if (art.Child == null) Icons.Small(item, art); };
                    Ui.Add(row, art, 1);
                    Ui.Add(row, title, 2);
                    if (!Seen(item))
                        Ui.Add(row, Light.B("暂不展示", () => { Remember(); Change(item, false); RefreshRows(); }), 3);
                    else
                        Ui.Add(row, Ui.Text(item.IsDownload ? "下载目录" : item.IsFolder ? "文件夹" : item.IsFile ? item.Ext.ToUpperInvariant() : "应用", 12, Light.Muted), 3);
                    var kind = Light.B("", () => { });
                    kind.Content = (cat == Selection.Pending ? "选择分类" : section.Key.Length > 0 ? section.Key : cat) + "   ﹀";
                    kind.HorizontalAlignment = HorizontalAlignment.Right;
                    kind.MaxWidth = 130;
                    kind.Background = Ui.Brush(cat == Selection.Pending ? "#FFF1DA" : "#EDF4FF");
                    kind.Foreground = Ui.Brush(cat == Selection.Pending ? "#955412" : "#315E9D");
                    kind.FontSize = 12;
                    kind.Padding = new(11, 5, 11, 5);
                    kind.ToolTip = (Draft.Categories.ContainsKey(item.Id) ? "你已指定分类" : cat == Selection.Pending ? "可先勾选，稍后再分类" : cat == Selection.Helper ? "开发组件或辅助程序，默认不推荐" : "自动分类") + " · 影响所有场景";
                    kind.Click += (_, _) => PickCategory(item, kind);
                    Ui.Add(row, kind, 4);
                    var menu = new ContextMenu();
                    menu.Opened += (_, _) =>
                    {
                        menu.Items.Clear();
                        var sub = new MenuItem { Header = "全局分类" };
                        foreach (string k in CategoryChoices(item))
                            sub.Items.Add(Ui.Option(k, () => Assign(item, k)));
                        sub.Items.Add(Ui.Option("自定义分类…", () => NewCategory(item)));
                        menu.Items.Add(sub);
                        menu.Items.Add(Ui.Option("恢复自动分类", () => Assign(item, null)));
                        if (item.IsFile)
                            menu.Items.Add(Ui.Option("改为跟随文件规则", () => { Remember(); Draft.S.Off.Remove(item.Id); Draft.S.On.Remove(item.Id); RefreshRows(); }));
                    };
                    row.ContextMenu = menu;
                    rows.Items.Add(row);
                }
            }
        }
        if (rows.Items.Count == (filters.SelectedIndex == 3 ? 1 : 0))
            rows.Items.Add(Light.T(filters.SelectedIndex == 3 ? "    暂无待归入应用" : "    没有匹配的项目", 14, Light.Muted));
        if (VisualTreeHelper.GetChildrenCount(rows) > 0 && VisualTreeHelper.GetChild(rows, 0) is Border br && br.Child is ScrollViewer scroll)
            scroll.ScrollToVerticalOffset(offset);
    }
    string Ask(string label) => Microsoft.VisualBasic.Interaction.InputBox(label, "GridDesk").Trim();
    void AddScene(bool copy)
    {
        string k = Ask(copy ? "复制到新场景，请输入名称" : "新场景名称");
        if (k.Length == 0)
            return;
        if (k.Length > 12 || Draft.Scenes.ContainsKey(k) || Draft.Scenes.Count >= 50)
        {
            MessageBox.Show("请使用 1 至 12 字且不重复的名称，最多 50 个场景。");
            return;
        }
        Draft.Scenes[k] = copy ? Config.Copy(Draft.S) : new();
        Draft.Current = k;
        RefreshAll();
    }
    void DeleteScene()
    {
        if (Draft.Scenes.Count <= 1)
            return;
        if (MessageBox.Show(this, "只移除本场景的显示设置，应用和文件均保留。", "移除 " + Draft.Current + "？", MessageBoxButton.YesNo) != MessageBoxResult.Yes)
            return;
        Draft.Scenes.Remove(Draft.Current);
        Draft.Current = Draft.Scenes.Keys.First();
        RefreshAll();
    }
    void AddApp()
    {
        var dlg = new Microsoft.Win32.OpenFileDialog { Filter = "应用与快捷方式|*.exe;*.lnk;*.url", DereferenceLinks = false };
        if (dlg.ShowDialog(this) == true && Identify?.Invoke(dlg.FileName) is Entry e)
        {
            Remember();
            if (!Draft.Added.Contains(e.Path))
                Draft.Added.Add(e.Path);
            if (!Items.Any(i => i.Id == e.Id))
                Items = Items.Append(e).ToArray();
            Change(e, true);
            RefreshRows();
        }
    }
    void Export()
    {
        var dlg = new Microsoft.Win32.SaveFileDialog { Filter = "GridDesk备份|*.json", FileName = "GridDesk-" + DateTime.Now.ToString("yyyyMMdd-HHmm") + ".json" };
        if (dlg.ShowDialog(this) == true)
            try
            {
                Draft.Save(dlg.FileName);
            }
            catch (Exception e) { MessageBox.Show(e.Message); }
    }
    void Import()
    {
        var dlg = new Microsoft.Win32.OpenFileDialog { Filter = "GridDesk备份|*.json" };
        if (dlg.ShowDialog(this) == true)
            try
            {
                Remember();
                Draft = Config.Load(dlg.FileName);
                Draft.Online = false;
                RefreshAll();
            }
            catch (Exception e) { MessageBox.Show(e.Message); }
    }
}
