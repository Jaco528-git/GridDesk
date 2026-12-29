using static GridDesk.Light;
namespace GridDesk;

internal sealed partial class Manager
{
    readonly StackPanel rail = new();
    readonly TextBlock headline = T("", 24, Ink, true);
    readonly DockPanel library = new();
    readonly Grid headerActions = new();
    readonly ScrollViewer options = new() { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
    readonly Button[] tabs = new Button[5];
    readonly string[] labels = ["全部", "已展示", "已隐藏", "待归入", "待分类"];
    readonly Button pageButton = B("布局与设置", () => { }, "\uE713");
    readonly Button extra = B("", () => { }, "\uE712");

    TextBlock hintSearch = T("搜索应用、文件或子分类", 13, Muted);
    bool setting;
    void ShowSection(bool show)
    {
        setting = show;
        library.Visibility = headerActions.Visibility = show ? Visibility.Collapsed : Visibility.Visible;
        options.Visibility = show ? Visibility.Visible : Visibility.Collapsed;
        pageButton.Background = Ui.Brush(show ? "#DCE9FF" : "#00000000");
        headline.Text = show ? "布局与设置" : Draft.Current;
        Count();
    }
    static string Sign(string name) => name switch
    {
        "日常" => "\uE80F",
        "科研" => "\uE9D2",
        "学习" => "\uE8F1",
        "娱乐" => "\uE7FC",
        "汇报" => "\uE7F4",
        "纯净" => "\uE753",
        _ => "\uECAA"
    };
    void SceneRail()
    {
        rail.Children.Clear();
        foreach (var k in Draft.Scenes.Keys)
        {
            var selected = Draft.Current == k;
            string color = selected ? Blue : Dim;
            var btn = B("", () => { scenes.SelectedItem = k; ShowSection(false); });
            btn.Margin = new(0, 2, 0, 2);
            btn.Height = 42;
            btn.HorizontalAlignment = HorizontalAlignment.Stretch;
            btn.Padding = new(12, 0, 10, 0);
            btn.HorizontalContentAlignment = HorizontalAlignment.Stretch;
            btn.Background = Ui.Brush(selected ? "#DCEAFF" : "#00000000");
            btn.ToolTip = k;
            System.Windows.Automation.AutomationProperties.SetName(btn, k);
            var grid = Ui.GridOf(23, 0, 17);
            Ui.Add(grid, Ui.Glyph(Sign(k), 17, color));
            var name = T(k, 14, color, selected);
            name.Margin = new(10, 0, 0, 0);
            Ui.Add(grid, name, 1);
            if (selected)
                Ui.Add(grid, new System.Windows.Shapes.Ellipse { Width = 6, Height = 6, Fill = Ui.Brush(Blue) }, 2);
            btn.Content = grid;
            rail.Children.Add(btn);
        }
        headline.Text = setting ? "布局与设置" : Draft.Current;
    }
    void RefreshCounts()
    {
        if (loading || tabs[0] == null)
            return;
        int vis = Items.Count(Shows), fresh = Items.Count(x => !Seen(x)), unknown = Items.Count(x => Selection.Unclear(Draft, x));
        int[] values = [Items.Length, vis, Items.Length - fresh - vis, fresh, unknown];
        for (int i = 0; i < tabs.Length; i++)
        {
            bool chosen = i == filters.SelectedIndex;
            tabs[i].Content = labels[i] + "  " + values[i];
            tabs[i].Foreground = Ui.Brush(chosen ? Blue : i == 3 && fresh > 0 ? Blue : i == 4 && unknown > 0 ? "#9D5B18" : Dim);
            tabs[i].Background = Ui.Brush(chosen ? "#E6EFFF" : i == 3 && fresh > 0 ? "#F0F6FF" : "#00000000");
            tabs[i].FontWeight = chosen ? FontWeights.SemiBold : FontWeights.Normal;
        }
        summary.Text = setting ? Draft.Current + " 场景   ·   应用后生效" : $"已展示 {vis} 项   ·   当前列表 {Filtered().Count()} 项";
    }
    void BuildShell(Config cfg)
    {
        Theme(this);
        Title = "GridDesk 1.12";
        Width = Math.Min(1080, SystemParameters.WorkArea.Width - 24);
        Height = Math.Min(780, SystemParameters.WorkArea.Height - 22);
        MinWidth = 750;
        MinHeight = 540;
        WindowStartupLocation = WindowStartupLocation.CenterScreen;
        var main = Ui.GridOf(192, 0);
        Content = main;
        var left = new DockPanel { Margin = new(14, 22, 14, 15) };
        Ui.Add(main, new Border { Child = left, Background = Ui.Grad("#F0F6FF", "#F2F5FA"), BorderThickness = new(0, 0, 1, 0), BorderBrush = Ui.Brush(Edge) });
        void dock(DockPanel host, UIElement e, Dock side = Dock.Top)
        {
            DockPanel.SetDock(e, side);
            host.Children.Add(e);
        }
        var logo = Ui.GridOf(40, 0);
        logo.Margin = new(4, 0, 0, 26);
        var mark = Ui.Frame(Ui.Glyph("\uECAA", 20, "#FFFFFF"), 11, Ui.Grad("#56ABFF", "#2E64E5"), "#37FFFFFF");
        mark.Width = mark.Height = 36;
        Ui.Add(logo, mark);
        var brand = T("GridDesk", 18, Ink, true);
        brand.Margin = new(9, 0, 0, 0);
        Ui.Add(logo, brand, 1);
        dock(left, logo);
        var lower = new StackPanel();
        dock(left, lower, Dock.Bottom);
        lower.Children.Add(new Border { Height = 1, Background = Ui.Brush(Edge), Margin = new(4, 10, 4, 10) });
        pageButton.Click += (_, _) => ShowSection(!setting);
        pageButton.HorizontalContentAlignment = HorizontalAlignment.Left;
        pageButton.Height = 39;
        lower.Children.Add(pageButton);
        var exit = B("退出并恢复桌面", () => Quit?.Invoke(), "\uE8BB");
        exit.HorizontalContentAlignment = HorizontalAlignment.Left;
        exit.Height = 38;
        lower.Children.Add(exit);
        var addRow = Ui.GridOf(0, 36);
        addRow.Margin = new(10, 0, 0, 4);
        Ui.Add(addRow, T("我的场景", 12, Muted, true));
        var add = B("", () => AddScene(false), "\uE710");
        add.ToolTip = "新建场景";
        Ui.Add(addRow, add, 1);
        dock(left, addRow);
        var list = new ScrollViewer { Content = rail, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        left.Children.Add(list);
        var right = new DockPanel { Background = Ui.Brush("#F8FAFD") };
        Ui.Add(main, right, 1);
        var bottom = Ui.GridOf(0, 81, 105, 118);
        bottom.Margin = new(21, 11, 22, 11);
        var undo = B("撤销", Undo, "\uE7A7");
        undo.HorizontalAlignment = HorizontalAlignment.Left;
        undo.ToolTip = "撤销最近一次勾选或分类调整";
        Ui.Add(bottom, undo);
        Ui.Add(bottom, B("取消", Close), 1);
        Ui.Add(bottom, B("预览布局", () => Preview?.Invoke(Config.Copy(Draft)), "\uE7F4", "line"), 2);
        Ui.Add(bottom, B("应用到桌面", () => { Draft.City = city.Text.Trim(); if (Draft.Online && Draft.City.Length == 0) { MessageBox.Show(this, "请输入要查询的城市。"); return; } Draft.Applied = true; Commit?.Invoke(Config.Copy(Draft)); }, "\uE73E", "main"), 3);
        dock(right, new Border { Child = bottom, Background = Brushes.White, BorderBrush = Ui.Brush(Edge), BorderThickness = new(0, 1, 0, 0) }, Dock.Bottom);
        var content = new DockPanel { Margin = new(24, 20, 24, 15) };
        right.Children.Add(content);
        var heading = Ui.GridOf(0, 270);
        heading.Margin = new(0, 0, 0, 17);
        var titles = new StackPanel();
        titles.Children.Add(headline);
        summary.Margin = new(1, 5, 0, 0);
        summary.Foreground = Ui.Brush(Muted);
        titles.Children.Add(summary);
        Ui.Add(heading, titles);
        dock(content, heading);
        var acts = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Center };
        acts.Children.Add(B("智能勾选", Smart, "\uE945", "tint"));
        acts.Children.Add(B("添加应用", AddApp, "\uE710", "line"));
        extra.ToolTip = "更多操作";
        extra.Click += (_, _) => ShowMenu(extra, ("重新扫描", () => Rescan?.Invoke()), ("复制当前场景", () => AddScene(true)), ("新建场景", () => AddScene(false)), ("移除当前场景", DeleteScene));
        acts.Children.Add(extra);
        headerActions.Children.Add(acts);
        Ui.Add(heading, headerActions, 1);
        var stack = new Grid();
        content.Children.Add(stack);
        stack.Children.Add(library);
        stack.Children.Add(options);
        foreach (var cb in new[] { rule, layout, categories, city, dockMode, loginScene })
        {
            cb.MinHeight = 34;
            cb.FontSize = 13;
            cb.VerticalContentAlignment = VerticalAlignment.Center;
            cb.Margin = new(0, 3, 0, 4);
        }
        search.BorderThickness = new(0);
        search.Background = Brushes.Transparent;
        search.Padding = new(34, 5, 9, 5);
        search.VerticalContentAlignment = VerticalAlignment.Center;
        search.FontSize = 13;
        search.MinHeight = 35;
        var sb = new Grid();
        sb.Children.Add(search);
        hintSearch.Margin = new(37, 0, 0, 0);
        hintSearch.IsHitTestVisible = false;
        sb.Children.Add(hintSearch);
        var lens = Ui.Glyph("\uE721", 15, Muted);
        lens.HorizontalAlignment = HorizontalAlignment.Left;
        lens.Margin = new(12, 0, 0, 0);
        lens.IsHitTestVisible = false;
        sb.Children.Add(lens);
        var bar = Ui.GridOf(0, 156, 43);
        var sf = Ui.Frame(sb, 9, Brushes.White, "#D9E2ED");
        sf.Margin = new(0, 3, 10, 4);
        Ui.Add(bar, sf);
        Ui.Add(bar, categories, 1);
        var rescan = B("", () => Rescan?.Invoke(), "\uE72C", "line");
        rescan.ToolTip = "重新扫描应用";
        rescan.Margin = new(7, 3, 0, 4);
        Ui.Add(bar, rescan, 2);
        dock(library, bar);
        var tabBar = new DockPanel { Margin = new(0, 6, 0, 9) };
        var batch = B("批量", () => { }, "\uE762");
        batch.Click += (_, _) => ShowMenu(batch, ("全选当前列表", () => Batch(true)), ("取消当前列表勾选", () => Batch(false)));
        dock(tabBar, batch, Dock.Right);
        var folding = B("折叠", () => ExpandList(false), "\uE70E");
        folding.ToolTip = "折叠全部分类";
        folding.Padding = new(7, 6, 7, 6);
        dock(tabBar, folding, Dock.Right);
        var allGroups = B("展开", () => ExpandList(true), "\uE70D");
        allGroups.ToolTip = "展开全部分类";
        allGroups.Padding = new(7, 6, 7, 6);
        dock(tabBar, allGroups, Dock.Right);
        var tabsWrap = new WrapPanel();
        tabBar.Children.Add(tabsWrap);
        dock(library, tabBar);
        for (int i = 0; i < 5; i++)
        {
            int index = i;
            var tab = B(labels[i], () => { if (index == 3) ShowInbox(); else if (index == 4) { if (filters.SelectedIndex != 4) TogglePending(); } else filters.SelectedIndex = index; });
            tab.Padding = new(8, 7, 8, 7);
            tab.Margin = new(0, 1, 4, 1);
            tab.FontSize = 13;
            tabs[i] = tab;
            tabsWrap.Children.Add(tab);
        }
        var note = T("点击分组可折叠，搜索自动展开匹配项。勾选仅影响当前场景，分类在所有场景共用。", 12, Muted);
        note.TextWrapping = TextWrapping.Wrap;
        note.Margin = new(3, 10, 0, 0);
        dock(library, note, Dock.Bottom);
        rows.Focusable = false;
        rows.SetValue(ScrollViewer.HorizontalScrollBarVisibilityProperty, ScrollBarVisibility.Disabled);
        rows.Background = Brushes.Transparent;
        rows.Padding = new(0);
        var itemStyle = new Style(typeof(ListBoxItem));
        itemStyle.Setters.Add(new Setter(Control.PaddingProperty, new Thickness(0)));
        itemStyle.Setters.Add(new Setter(Control.HorizontalContentAlignmentProperty, HorizontalAlignment.Stretch));
        itemStyle.Setters.Add(new Setter(Control.TemplateProperty, (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
  <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="ListBoxItem">
  <Border x:Name="row" Background="Transparent" CornerRadius="7"><ContentPresenter/></Border>
  <ControlTemplate.Triggers><Trigger Property="IsMouseOver" Value="True"><Setter TargetName="row" Property="Background" Value="#EFF6FF"/></Trigger></ControlTemplate.Triggers>
  </ControlTemplate>
  """)));
        rows.ItemContainerStyle = itemStyle;
        var plate = Ui.Frame(rows, 14, Brushes.White, Edge);
        plate.Padding = new(7, 4, 5, 5);
        library.Children.Add(plate);
        BuildOptions();
        ShowSection(false);
    }

    void BuildOptions()
    {
        var panels = Ui.GridOf(0, 0);
        var left = new StackPanel { Margin = new(0, 0, 7, 0) };
        var right = new StackPanel { Margin = new(7, 0, 3, 0) };
        Ui.Add(panels, left);
        Ui.Add(panels, right, 1);
        options.Content = panels;
        StackPanel group(StackPanel parent, string icon, string title)
        {
            var container = new StackPanel { Margin = new(17, 14, 17, 17) };
            var frame = Ui.Frame(container, 14, Brushes.White, Edge);
            frame.Margin = new(0, 0, 0, 13);
            parent.Children.Add(frame);
            var head = Ui.GridOf(30, 0);
            head.Margin = new(0, 0, 0, 10);
            var logo = Ui.Frame(Ui.Glyph(icon, 15, Blue), 8, Ui.Brush("#EAF2FF"), "#EAF2FF");
            logo.Height = logo.Width = 30;
            Ui.Add(head, logo);
            var label = T(title, 15, Ink, true);
            label.Margin = new(9, 0, 0, 0);
            Ui.Add(head, label, 1);
            container.Children.Add(head);
            return container;
        }
        void line(StackPanel p, string text, FrameworkElement el)
        {
            var t = T(text, 13, Dim);
            t.Margin = new(0, 8, 0, 2);
            p.Children.Add(t);
            p.Children.Add(el);
        }
        void note(StackPanel p, string text)
        {
            var t = T(text, 12, Muted);
            t.Margin = new(0, 6, 0, 6);
            t.TextWrapping = TextWrapping.Wrap;
            p.Children.Add(t);
        }
        void toggle(StackPanel p, CheckBox ck, string title)
        {
            ck.Style = new Style(typeof(CheckBox));
            ck.MinWidth = 0;
            ck.MinHeight = 0;
            ck.Height = 26;
            ck.Width = 39;
            ck.HorizontalAlignment = HorizontalAlignment.Center;
            ck.Template = Light.Switch;
            ck.Cursor = Cursors.Hand;
            ck.VerticalAlignment = VerticalAlignment.Center;
            System.Windows.Automation.AutomationProperties.SetName(ck, title);
            var row = Ui.GridOf(0, 40);
            row.Height = 38;
            var label = T(title, 13, Ink);
            label.TextWrapping = TextWrapping.Wrap;
            Ui.Add(row, label);
            Ui.Add(row, ck, 1);
            p.Children.Add(row);
        }
        void scale(StackPanel p, Slider s, string title, string unit)
        {
            s.Foreground = Ui.Brush(Blue);
            var row = Ui.GridOf(0, 65);
            row.Margin = new(0, 8, 0, 4);
            Ui.Add(row, T(title, 13, Dim));
            var value = T("", 13, Blue, true);
            value.TextAlignment = TextAlignment.Right;
            Ui.Add(row, value, 1);
            p.Children.Add(row);
            void update() => value.Text = ((int)s.Value).ToString() + unit;
            s.ValueChanged += (_, _) => update();
            update();
            p.Children.Add(s);
        }
        rule.ItemsSource = new[] { "全部", "文档", "仅文件夹", "指定" };
        layout.ItemsSource = new[] { "双侧", "左侧", "右侧", "底部" };
        dockMode.ItemsSource = new[] { "左屏优先", "主屏右侧", "主屏左侧", "副屏", "仅避让" };
        filters.ItemsSource = labels;
        filters.SelectedIndex = 0;
        city.IsEditable = true;
        city.ItemsSource = new[] { "上海", "北京", "南京", "杭州", "广州", "青岛", "沈阳", "长春", "哈尔滨", "成都", "深圳", "武汉", "天津", "西安", "苏州", "重庆" };
        var p = group(left, "\uE7F4", "屏幕与布局");
        toggle(p, twoScreens, ScreenMap.Read().Other != null ? "启用双屏分区" : "双屏分区（当前单屏）");
        line(p, "卡片排列", layout);
        note(p, "拖动卡片标题或天气文字时，蓝色轮廓会预览落点。松手后自动对齐，固定的卡片优先保留位置。");
        line(p, "挂件初始位置", dockMode);
        note(p, "初始位置只用于还没摆放过的挂件。两个挂件都能跨屏拖动，松手后自动记住位置，靠近网格线才吸附。滴答清单占 6 行 2 列，额度浮窗占 3 行 2 列。");
        p.Children.Add(B("恢复本场景挂件默认位置", () => { Remember(); Draft.S.WidgetCells.Clear(); }, "\uE777", "line"));
        p.Children.Add(B("恢复本场景自动排列", () => { Remember(); Draft.S.ResetPins(ScreenMap.Read().Profile); Draft.S.Orders.Clear(); }, "\uE777", "line"));
        p = group(left, "\uE8B7", "文件与场景");
        line(p, "文件自动显示规则", rule);
        toggle(p, downloads, "整理下载目录（所有场景）");
        note(p, "只看第一层，按场景的文件规则展示。下载的安装包进入待归入，不会自动运行。");
        p.Children.Add(B("清除本场景的文件例外", () => { Remember(); Draft.S.Off.RemoveWhere(k => k.StartsWith("file:")); Draft.S.On.RemoveWhere(k => k.StartsWith("file:")); RefreshRows(); }, "", "line"));
        p.Children.Add(B("复制当前场景", () => AddScene(true), "\uE8C8", "line"));
        p.Children.Add(B("移除当前场景", DeleteScene, "\uE74D", "warn"));
        p = group(right, "\uE790", "卡片外观");
        toggle(p, glass, "使用系统磨砂材质");
        scale(p, size, "图标大小", " px");
        scale(p, opacity, "卡片底色浓度", "%");
        p = group(right, "\uE706", "天气与场景栏");
        toggle(p, weather, "显示天气与场景栏");
        toggle(p, online, "启用联网天气");
        line(p, "城市（可输入）", city);
        note(p, "启用并应用后向 Open-Meteo 查询城市天气。离线时显示日期。");
        p = group(right, "\uE713", "启动与备份");
        toggle(p, autorun, "登录 Windows 时自启");
        autorun.IsChecked = Login.Enabled;
        line(p, "登录时显示", loginScene);
        note(p, "登录后在后台自动应用所选场景。双击托盘图标可打开管理窗口。");
        p.Children.Add(B("导出选择与布局", Export, "\uE898", "line"));
        p.Children.Add(B("从备份预览", Import, "\uE8E5", "line"));
        note(p, "备份保存在本机，可能包含个人文件路径。");
    }
}
