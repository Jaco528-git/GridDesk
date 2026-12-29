namespace GridDesk;

internal sealed partial class Manager
{

    readonly LinkedList<Config> history = new();
    void Remember()
    {
        history.AddLast(Config.Copy(Draft));
        if (history.Count > 24)
            history.RemoveFirst();
    }
    void Undo()
    {
        if (history.Last == null)
        {
            summary.Text = "暂无可撤销的勾选或分类修改。";
            return;
        }
        Draft = history.Last.Value;
        history.RemoveLast();
        RefreshAll();
    }
    void TogglePending()
    {
        bool pending = filters.SelectedIndex == 4;
        loading = true;
        search.Clear();
        categories.SelectedIndex = 0;
        filters.SelectedIndex = pending ? 0 : 4;
        loading = false;
        RefreshRows();
        if (rows.Items.Count > 0)
            rows.ScrollIntoView(rows.Items[0]);
    }
    IEnumerable<string> CategoryChoices(Entry item)
    {
        var groups = Config.Groups.Concat(Draft.Categories.Values).Distinct().Where(k => k != Selection.Pending);
        return item.IsFile ? groups : groups.Where(k => k is not ("文件夹" or "文档" or "图片" or "其他文件" or "压缩包"));
    }
    void Assign(Entry e, string? key)
    {
        Remember();
        Draft.Subgroups.Remove(e.Id);
        if (key == null)
            Draft.Categories.Remove(e.Id);
        else
            Draft.Categories[e.Id] = key;
        Draft.Expanded.Add(Draft.Category(e));
        RefreshAll();
    }
    void NewCategory(Entry item)
    {
        string key = Ask("输入分类名称（所有场景共用）");
        if (key.Length == 0)
            return;
        if (key.Length > 28 || key is "@weather" or "全部分类" or Selection.Pending)
        {
            MessageBox.Show(this, "请换一个不超过 28 字的名称。");
            return;
        }
        Assign(item, key);
    }
    void PickCategory(Entry item, Button owner)
    {
        var menu = new ContextMenu { PlacementTarget = owner, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom, MaxHeight = 500 };
        menu.Items.Add(new MenuItem { Header = "选定后所有场景共用", IsEnabled = false });
        var category = Draft.Category(item);
        if (!item.IsFile && Sections.Choices(category).Length > 0)
        {
            var sub = new MenuItem { Header = "细分到 · " + category };
            foreach (string label in Sections.Choices(category))
            {
                var pick = Ui.Option(label, () => SetSub(item, label));
                pick.IsChecked = Sections.Sub(Draft, item) == label;
                sub.Items.Add(pick);
            }
            sub.Items.Add(Ui.Option("恢复自动细分", () => SetSub(item, null)));
            menu.Items.Add(sub);
            menu.Items.Add(new Separator());
        }
        foreach (string k in CategoryChoices(item))
        {
            var opt = Ui.Option(k, () => Assign(item, k));
            opt.IsChecked = Draft.Category(item) == k;
            menu.Items.Add(opt);
        }
        menu.Items.Add(new Separator());
        menu.Items.Add(Ui.Option("新建分类…", () => NewCategory(item)));
        menu.Items.Add(Ui.Option("恢复自动分类", () => Assign(item, null)));
        menu.IsOpen = true;
    }
    void SetSub(Entry item, string? label)
    {
        Remember();
        if (label == null)
            Draft.Subgroups.Remove(item.Id);
        else
            Draft.Subgroups[item.Id] = label;
        string cat = Draft.Category(item);
        Draft.Expanded.Add(cat);
        Draft.FoldedSubs.Remove(cat + "/" + Sections.Sub(Draft, item));
        RefreshRows();
    }
    void Smart()
    {
        if (filters.SelectedIndex == 3)
        {
            var incoming = Filtered().Where(e => !Seen(e) && Selection.Safe(e) && !Selection.Unclear(Draft, e) && !Draft.S.Muted.Contains(Draft.Category(e))).Select(e => new Selection.Proposal(e, Sections.Sub(Draft, e), false)).ToList();
            if (incoming.Count == 0)
            {
                summary.Text = "没有可直接确认的建议，请手动选择分类。";
                return;
            }
            var review = new SuggestionWindow(this, Draft, incoming);
            if (review.ShowDialog() == true)
            {
                Remember();
                foreach (var p in review.Accepted)
                    Change(p.Item, true);
                RefreshRows();
            }
            return;
        }
        if (filters.SelectedIndex == 4)
        {
            MessageBox.Show(this, "请先点“选择分类”。确认用途后，可以回到全部应用使用智能勾选。", "智能勾选");
            return;
        }
        var available = Selection.Suggestions(Draft, Filtered());
        if (available.Count == 0)
        {
            MessageBox.Show(this, Draft.Current is "汇报" or "纯净" ? "这个场景只使用你的手动选择。" : "当前筛选范围内没有可补选的推荐应用。已选项目会保留，待分类和待归入的项目需要手动确认。", "智能勾选 · " + Draft.Current);
            return;
        }
        var picker = new SuggestionWindow(this, Draft, available);
        if (picker.ShowDialog() == true)
            AcceptSuggestions(picker.Accepted);
    }
    void AcceptSuggestions(IEnumerable<Selection.Proposal> picks)
    {
        var candidates = Items.ToDictionary(e => e.Id);
        var list = picks.Where(p => candidates.TryGetValue(p.Item.Id, out var item) && Selection.Reason(Draft, item) != null && !Draft.S.Show(item)).ToList();
        if (list.Count == 0)
            return;
        Remember();
        foreach (var pick in list)
            Change(pick.Item, true);
        RefreshRows();
        summary.Text = $"{Draft.Current}   已补选 {list.Count} 项  ·  共展示 {Items.Count(Shows)} 项  ·  可撤销，应用后保存";
    }
}
internal sealed class SuggestionWindow : Window
{
    readonly List<(Selection.Proposal suggestion, CheckBox check)> rows = [];
    internal List<Selection.Proposal> Accepted => rows.Where(r => r.check.IsChecked == true).Select(r => r.suggestion).ToList();
    internal SuggestionWindow(Window owner, Config draft, List<Selection.Proposal> suggestions)
    {
        Owner = owner;
        WindowStartupLocation = WindowStartupLocation.CenterOwner;
        ShowInTaskbar = false;
        Title = "智能勾选 · " + draft.Current;
        Width = Math.Min(650, SystemParameters.WorkArea.Width - 32);
        Height = Math.Min(593, SystemParameters.WorkArea.Height - 40);
        MinWidth = 475;
        MinHeight = 360;
        Light.Theme(this);
        var dock = new DockPanel { Margin = new(20) };
        Content = dock;
        var title = Light.T(draft.Current + "  ·  推荐补选", 21, Light.Ink, true);
        DockPanel.SetDock(title, Dock.Top);
        dock.Children.Add(title);
        var desc = Ui.Text("只补选当前筛选范围内的应用。已勾选项不变，手动取消过的项目默认不选。", 13, "#566A86");
        desc.TextWrapping = TextWrapping.Wrap;
        desc.Margin = new(0, 9, 0, 14);
        DockPanel.SetDock(desc, Dock.Top);
        dock.Children.Add(desc);
        var foot = Ui.GridOf(0, 86, 145);
        foot.Margin = new(0, 13, 0, 0);
        DockPanel.SetDock(foot, Dock.Bottom);
        dock.Children.Add(foot);
        var selected = Ui.Text("", 13, "#235DC3");
        Ui.Add(foot, selected);
        var cancel = Light.B("取消", () => DialogResult = false);
        cancel.IsCancel = true;
        Ui.Add(foot, cancel, 1);
        var apply = Light.B("补选到清单", () => DialogResult = true, "", "main");
        Ui.Add(foot, apply, 2);
        void Count()
        {
            int n = Accepted.Count;
            selected.Text = $"已选 {n} / {rows.Count} 项";
            apply.IsEnabled = n > 0;
        }
        var stack = new StackPanel();
        dock.Children.Add(Ui.Frame(new ScrollViewer { Content = stack, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled }, 14, Brushes.White, Light.Edge));
        foreach (var p in suggestions.OrderBy(t => t.ManuallyOff).ThenBy(t => draft.Category(t.Item)).ThenBy(t => t.Item.Name))
        {
            var line = Ui.GridOf(34, 0, 113, 162);
            line.Height = 43;
            line.Margin = new(12, 1, 8, 1);
            var check = Light.Check();
            check.IsChecked = !p.ManuallyOff;
            System.Windows.Automation.AutomationProperties.SetName(check, p.Item.Name);
            rows.Add((p, check));
            check.Click += (_, _) => Count();
            Ui.Add(line, check);
            var name = Light.T(p.Item.Name);
            name.ToolTip = p.Item.Path;
            name.Cursor = Cursors.Hand;
            name.MouseLeftButtonUp += (_, _) => { check.IsChecked = check.IsChecked != true; Count(); };
            Ui.Add(line, name, 1);
            Ui.Add(line, Ui.Text(draft.Category(p.Item), 12, "#285EB0"), 2);
            Ui.Add(line, Ui.Text(p.ManuallyOff ? "曾手动取消" : p.Explanation, 12, p.ManuallyOff ? "#985115" : "#586B84"), 3);
            stack.Children.Add(line);
        }
        Count();
    }
}
