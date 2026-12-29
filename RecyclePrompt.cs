namespace GridDesk;

internal static class RecyclePrompt
{
    internal static bool ShowFor(Card card, Entry[] items)
    {
        var w = Build(items);
        w.Owner = card;
        w.WindowStartupLocation = WindowStartupLocation.CenterOwner;
        return w.ShowDialog() == true;
    }
    internal static Window Build(params Entry[] items)
    {
        var item = items[0];
        bool many = items.Length > 1;
        int folders = items.Count(x => x.IsFolder);
        string subject = folders == 0 ? $"{items.Length} 个文件" : folders == items.Length ? $"{folders} 个文件夹" : $"{items.Length - folders} 个文件和 {folders} 个文件夹";
        var dialog = new Window
        {
            Title = "GridDesk · 移到回收站",
            Width = 470,
            SizeToContent = SizeToContent.Height,
            ResizeMode = ResizeMode.NoResize,
            ShowInTaskbar = false
        };
        Light.Theme(dialog);
        var panel = new StackPanel { Margin = new Thickness(23, 20, 23, 18) };
        dialog.Content = panel;
        panel.Children.Add(Light.T(many ? $"将 {subject} 移到回收站？" : item.IsFolder ? "将这个文件夹移到回收站？" : "将这个文件移到回收站？", 19, Light.Ink, true));
        if (many)
        {
            var stack = new StackPanel { Margin = new(12, 10, 10, 10) };
            bool mixed = items.Any(e => e.IsDownload != item.IsDownload);
            var folder = Light.T(mixed ? "来源包含桌面和下载目录，请逐项核对" : Path.GetDirectoryName(item.Path) ?? "", 12, Light.Dim);
            folder.TextWrapping = TextWrapping.Wrap;
            folder.Margin = new(2, 0, 0, 6);
            stack.Children.Add(folder);
            var list = new StackPanel();
            foreach (var entry in items)
            {
                var line = Ui.GridOf(31, 0);
                line.Margin = new(0, 4, 2, 4);
                Ui.Add(line, Icons.Art(entry, 22));
                var name = Light.T((mixed ? (entry.IsDownload ? "[下载]  " : "[桌面]  ") : "") + (entry.IsFolder ? "[文件夹]  " : "") + entry.Name, 13, Light.Ink);
                name.TextWrapping = TextWrapping.Wrap;
                name.Margin = new(5, 0, 0, 0);
                Ui.Add(line, name, 1);
                list.Children.Add(line);
            }
            stack.Children.Add(new ScrollViewer { Content = list, MaxHeight = Math.Min(255, SystemParameters.WorkArea.Height * .42), VerticalScrollBarVisibility = ScrollBarVisibility.Auto, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled });
            var group = Ui.Frame(stack, 12, Brushes.White, Light.Edge);
            group.Margin = new(0, 15, 0, 12);
            panel.Children.Add(group);
        }
        else
        {
            var row = Ui.GridOf(48, 0);
            row.Margin = new(11, 12, 13, 12);
            Ui.Add(row, Icons.Art(item, 34));
            var details = new StackPanel { Margin = new(6, 0, 0, 0) };
            var title = Light.T(item.Name, 14, Light.Ink, true);
            title.TextWrapping = TextWrapping.Wrap;
            details.Children.Add(title);
            var parent = Light.T(Path.GetDirectoryName(item.Path) ?? "", 12, Light.Dim);
            parent.TextWrapping = TextWrapping.Wrap;
            parent.Margin = new(0, 3, 0, 0);
            details.Children.Add(parent);
            Ui.Add(row, details, 1);
            var tile = Ui.Frame(row, 12, Brushes.White, Light.Edge);
            tile.Margin = new(0, 15, 0, 12);
            panel.Children.Add(tile);
        }
        var text = Light.T(folders > 0 ? "文件夹及其全部内容将一起移到回收站。此操作会影响原文件与所有场景。" : "原文件将从所在目录和所有场景中移除，可在回收站还原。", 13, folders > 0 ? "#9F3E35" : Light.Dim);
        text.TextWrapping = TextWrapping.Wrap;
        panel.Children.Add(text);
        var buttons = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new(0, 16, 0, 0) };
        var cancel = Light.B("取消", () => dialog.DialogResult = false, "", "line");
        cancel.Width = 88;
        cancel.IsCancel = true;
        var send = Light.B(many ? $"移到回收站（{items.Length}）" : "移到回收站", () => dialog.DialogResult = true, "\uE74D", "warn");
        send.Background = Ui.Brush("#FCE6E9");
        send.Margin = new(8, 2, 2, 2);
        buttons.Children.Add(cancel);
        buttons.Children.Add(send);
        panel.Children.Add(buttons);
        dialog.Loaded += (_, _) => cancel.Focus();
        return dialog;
    }
}
