using System.Windows.Controls.Primitives;
using System.Windows.Markup;
namespace GridDesk;

internal static class Flyouts
{
    static ControlTemplate Template(string type, string body) => (ControlTemplate)XamlReader.Parse(
     "<ControlTemplate xmlns=\"http://schemas.microsoft.com/winfx/2006/xaml/presentation\" xmlns:x=\"http://schemas.microsoft.com/winfx/2006/xaml\" TargetType=\"" + type + "\">" + body + "</ControlTemplate>");
    const string Paper = """
 <Border Background="Transparent" Padding="11"><Grid>
  <Border Background="White" CornerRadius="15">
   <Border.Effect><DropShadowEffect Color="#172A49" ShadowDepth="3" BlurRadius="14" Opacity="0.22" Direction="270"/></Border.Effect>
  </Border>
  <Border Background="#FFFBFCFE" BorderBrush="#FFD8E1ED" BorderThickness="1" Padding="6" CornerRadius="15">
   <StackPanel KeyboardNavigation.DirectionalNavigation="Cycle">
 """;
    const string List = """
    <ScrollViewer MaxHeight="440" HorizontalScrollBarVisibility="Disabled" VerticalScrollBarVisibility="Auto" Focusable="False">
     <ItemsPresenter KeyboardNavigation.DirectionalNavigation="Cycle" KeyboardNavigation.TabNavigation="Cycle"/>
    </ScrollViewer>
   </StackPanel>
  </Border>
 </Grid></Border>
 """;
    static readonly ControlTemplate Sheet = Template("ItemsControl", Paper + """<ContentPresenter Content="{TemplateBinding Tag}"/>""" + List);
    static readonly ControlTemplate Rule = Template("Separator", """<Border Margin="10,5" Background="#E3E9F1" Height="1"/>""");
    static readonly ControlTemplate Row = Template("MenuItem", """
 <Grid>
  <Border x:Name="bg" Background="Transparent" CornerRadius="9" Padding="10,0">
   <Grid>
    <Grid.ColumnDefinitions>
     <ColumnDefinition Width="Auto"/><ColumnDefinition Width="*"/><ColumnDefinition Width="Auto"/><ColumnDefinition Width="Auto"/>
    </Grid.ColumnDefinitions>
    <ContentPresenter Content="{TemplateBinding Icon}" VerticalAlignment="Center" HorizontalAlignment="Center" Margin="0,0,11,0"/>
    <TextBlock x:Name="name" Text="{TemplateBinding Header}" Grid.Column="1" VerticalAlignment="Center" TextTrimming="CharacterEllipsis"/>
    <TextBlock Text="{TemplateBinding InputGestureText}" Grid.Column="2" VerticalAlignment="Center" Foreground="#65768D" FontSize="12" Margin="6,0,0,0"/>
    <Path x:Name="next" Grid.Column="3" Stroke="#668098" StrokeThickness="1.5" Margin="10,0,3,0" StrokeLineJoin="Round" StrokeStartLineCap="Round" StrokeEndLineCap="Round" Visibility="Collapsed" VerticalAlignment="Center" Data="M1,1 L5,5 1,9"/>
    <Path x:Name="check" Grid.Column="3" Stroke="#2465CF" StrokeThickness="2" Margin="6,0,3,0" StrokeLineJoin="Round" StrokeStartLineCap="Round" StrokeEndLineCap="Round" Visibility="Collapsed" VerticalAlignment="Center" Data="M1,6 L5,10 13,2"/>
   </Grid>
  </Border>
  <Popup x:Name="PART_Popup" AllowsTransparency="True" Focusable="False" Placement="Right" HorizontalOffset="-6" VerticalOffset="-18" PopupAnimation="Fade" IsOpen="{Binding IsSubmenuOpen,RelativeSource={RelativeSource TemplatedParent},Mode=OneWay}">
 """ + Paper + List + """
  </Popup>
 </Grid>
 <ControlTemplate.Triggers>
  <Trigger Property="Tag" Value="size-choice"><Setter TargetName="check" Property="Visibility" Value="Hidden"/></Trigger>
  <Trigger Property="HasItems" Value="True"><Setter TargetName="next" Property="Visibility" Value="Visible"/></Trigger>
  <Trigger Property="IsChecked" Value="True">
   <Setter TargetName="check" Property="Visibility" Value="Visible"/>
   <Setter TargetName="name" Property="Foreground" Value="#175CB8"/>
   <Setter TargetName="name" Property="FontWeight" Value="SemiBold"/>
   <Setter TargetName="bg" Property="Background" Value="#E5F0FF"/>
  </Trigger>
  <Trigger Property="IsHighlighted" Value="True"><Setter TargetName="bg" Property="Background" Value="#EAF0F8"/></Trigger>
  <Trigger Property="IsSubmenuOpen" Value="True"><Setter TargetName="bg" Property="Background" Value="#E5F0FF"/></Trigger>
  <Trigger Property="IsEnabled" Value="False"><Setter TargetName="bg" Property="Opacity" Value="0.42"/></Trigger>
 </ControlTemplate.Triggers>
 """);

    const string Tiles = "M3,3H10V10H3Z M14,3H21V10H14Z M3,14H10V21H3Z M14,14H21V21H14Z";
    static string Symbol(string title) => title switch
    {
        "日常" => "M2.5,11L12,3L21.5,11 M5,9V20H10V14H14V20H19V9",
        "娱乐" => "M8,6H16Q20,6 21,12L22,17Q22,21 18.5,18.5L15.5,15.5H8.5L5.5,18.5Q2,21 2,17L3,12Q4,6 8,6Z M6,11H10M8,9V13M15,12H15.3M17.5,10H17.8",
        "管理桌面" or "管理桌面…" => "M3,7H7M13,7H21M3,17H11M17,17H21 M7,7A3,3 0 1 1 13,7A3,3 0 1 1 7,7 M11,17A3,3 0 1 1 17,17A3,3 0 1 1 11,17",
        "隐藏这组" or "从当前场景隐藏" => "M3,3L21,21 M6,6.5Q3,9 2,12Q7,20 15,18 M9,5.5Q17,4 22,12L19,16 M9,9A4,4 0 0 0 15,15",
        "卡片大小" => "M4,10V4H10 M14,4H20V10 M4,14V20H10 M14,20H20V14",
        "位置与显示器" or "移到主屏" => "M2,4H22V17H2Z M12,17V21 M8,21H16",
        "移到副屏" => "M4,13H2V3H17V6 M7,9H22V20H7Z",
        "固定当前位置" => "M8,3H16M9,3V10L5,14V15H19V14L15,10V3 M12,15V21",
        "解除固定" => "M3,3L21,21 M8,3H16 M15,3V10L19,14 M8,11L5,14V15H15M12,15V21",
        "重排当前场景" or "自动安排这张卡片" or "重新扫描" => "M4,4V10H10 M4,10A8.4,8.4 0 0 1 20,9 M20,20V14H14 M20,14A8.4,8.4 0 0 1 4,15",
        "退出并恢复桌面" => "M12,2V11 M6.5,5.5A8.5,8.5 0 1 0 17.5,5.5",
        "打开" => "M10,5H4V20H19V14 M11,13L21,3M14,3H21V10",
        "打开所在位置" => "M2,6V19H22V7H11L9,4H2Z M3,10H21",
        "复制路径" or "复制当前场景" => "M9,9H21V21H9Z M5,15H3V3H15V5",
        "移到回收站…" or "移除当前场景" => "M3,6H21M9,6V3H15V6M5,6L6,21H18L19,6 M10,10V17M14,10V17",
        "新建场景" => "M4,12H20M12,4V20",
        "查看待归入应用" => "M3,5H21V19H3Z M3,13H8L10,16H14L16,13H21",
        "紧凑" => "M3,5H21V19H3Z M3,12H21",
        "窄卡" => "M5,3H19V21H5Z M12,3V21M5,12H19",
        "单行" => "M2,8H22V16H2Z M9,8V16M15,8V16",
        "展开" => "M4,3H20V21H4Z M4,9H20M4,15H20",
        "自动" => "M12,2L14.5,9.5L22,12L14.5,14.5L12,22L9.5,14.5L2,12L9.5,9.5Z",
        _ => Tiles
    };
    static FrameworkElement Line(string data, string color, double size)
    {
        var box = new Canvas { Width = 24, Height = 24 };
        box.Children.Add(new System.Windows.Shapes.Path
        {
            Data = Geometry.Parse(data),
            Stroke = Ui.Brush(color),
            StrokeThickness = 2,
            StrokeLineJoin = PenLineJoin.Round,
            StrokeStartLineCap = PenLineCap.Round,
            StrokeEndLineCap = PenLineCap.Round
        });
        return new Viewbox { Child = box, Width = size, Height = size };
    }
    internal static FrameworkElement SceneIcon(string key, double size = 26)
    {
        var fill = key switch
        {
            "日常" => Ui.Grad("#519BFF", "#2869D8"),
            "娱乐" => Ui.Grad("#A183FF", "#7654D8"),
            _ => Ui.Grad("#4FAEBA", "#21858E")
        };
        return new Border { Background = fill, Width = size, Height = size, CornerRadius = new(size * .32), Child = Line(Symbol(key), "#FFFFFF", size * .75) };
    }
    static void Rows(ItemCollection items, bool scenes = false, bool nested = false)
    {
        foreach (var raw in items)
        {
            if (raw is Separator sep)
            {
                sep.Template = Rule;
                continue;
            }
            if (raw is not MenuItem m)
                continue;
            var key = m.Header.ToString() ?? "";
            bool warning = !scenes && (key == "退出并恢复桌面" || m.InputGestureText == "Delete" || key == "移除当前场景");
            m.Template = Row;
            m.Height = scenes ? 44 : 35;
            m.MinWidth = nested ? 200 : 0;
            if (nested && m.InputGestureText.Length > 0)
                m.Tag = "size-choice";
            m.Cursor = Cursors.Hand;
            m.FontFamily = new FontFamily("Microsoft YaHei UI, Segoe UI");
            m.FontSize = scenes ? 14 : 13;
            m.Foreground = Ui.Brush(warning ? "#BC3947" : "#233248");
            m.Icon = scenes ? SceneIcon(key) : Line(Symbol(key), warning ? "#C04250" : "#536C8B", 18);
            if (m.HasItems)
                Rows(m.Items, false, true);
        }
    }
    internal static void Style(ContextMenu menu, double width = 226, FrameworkElement? heading = null, bool scenes = false)
    {
        menu.SnapsToDevicePixels = true;
        menu.UseLayoutRounding = true;
        menu.HasDropShadow = false;
        menu.Template = Sheet;
        menu.Width = width + 22;
        menu.Tag = heading;
        menu.Background = Brushes.Transparent;
        Rows(menu.Items, scenes);
    }
    internal static FrameworkElement Title(Config cfg, string title, int count)
    {
        var row = Ui.GridOf(24, 0, 54);
        row.Margin = new(9, 6, 9, 6);
        Ui.Add(row, Badges.Make(cfg, title, 22));
        var name = Ui.Text(title, 13, "#25344A", true);
        name.Margin = new(8, 0, 0, 0);
        Ui.Add(row, name, 1);
        var total = Ui.Text(count + " 项", 12, "#65768D");
        total.HorizontalAlignment = HorizontalAlignment.Right;
        Ui.Add(row, total, 2);
        return row;
    }
    internal static ContextMenu Scenes(Config cfg, Action<string> choose)
    {
        var menu = new ContextMenu();
        foreach (string key in cfg.Scenes.Keys)
        {
            var item = Ui.Option(key, () => choose(key));
            item.IsChecked = key == cfg.Current;
            menu.Items.Add(item);
        }
        var caption = Ui.Text("切换场景", 12, "#597089", true);
        caption.Margin = new(11, 5, 0, 6);
        Style(menu, cfg.Scenes.Keys.Any(k => k.Length > 5) ? 254 : 184, caption, true);
        return menu;
    }
    internal static FrameworkElement SwitchLabel(string key)
    {
        var row = Ui.GridOf(21, 0, 14);
        row.Width = 76;
        Ui.Add(row, SceneIcon(key, 20));
        var label = Ui.Text(key, 13, "#FFFFFF", true);
        label.Margin = new(5, 0, 1, 0);
        Ui.Add(row, label, 1);
        Ui.Add(row, Line("M4,9L12,16L20,9", "#F4F8FF", 14), 2);
        return row;
    }
    internal static void Open(ContextMenu menu, Button button)
    {
        menu.PlacementTarget = button;
        menu.Placement = PlacementMode.Bottom;
        menu.HorizontalOffset = button.ActualWidth - menu.Width + 11;
        menu.VerticalOffset = -7;
        menu.Closed += Reset;
        menu.IsOpen = true;
        static void Reset(object sender, RoutedEventArgs e)
        {
            var current = (ContextMenu)sender;
            current.Closed -= Reset;
            current.ClearValue(ContextMenu.PlacementTargetProperty);
            current.ClearValue(ContextMenu.PlacementProperty);
            current.ClearValue(ContextMenu.HorizontalOffsetProperty);
            current.ClearValue(ContextMenu.VerticalOffsetProperty);
        }
    }
}
