namespace GridDesk;

internal static class Light
{
    public const string Ink = "#182A42", Dim = "#536782", Muted = "#637892", Blue = "#175CCE", Edge = "#DEE7F1", Soft = "#F4F7FC";
    internal static TextBlock T(string text, double sz = 14, string color = Ink, bool bold = false) => Ui.Text(text, sz, color, bold);
    internal static void Theme(Window w)
    {
        w.Resources.MergedDictionaries.Add(new ResourceDictionary { Source = new Uri("pack://application:,,,/PresentationFramework.Fluent;component/Themes/Fluent.Light.xaml") });
        w.Background = Ui.Brush("#F7F9FD");
        w.Foreground = Ui.Brush(Ink);
        w.UseLayoutRounding = true;
        w.SnapsToDevicePixels = true;
        TextOptions.SetTextFormattingMode(w, TextFormattingMode.Display);
        w.FontFamily = new FontFamily("Microsoft YaHei UI, Segoe UI");
        w.FontSize = 14;
        w.SourceInitialized += (_, _) => { int off = 0; DwmSetWindowAttribute(new WindowInteropHelper(w).Handle, 20, ref off, 4); };
    }
    [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr window, int attr, ref int value, int size);
    internal static readonly ControlTemplate ButtonFace = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
 <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="Button">
 <Grid><Border Background="{TemplateBinding Background}" CornerRadius="9" BorderThickness="{TemplateBinding BorderThickness}" BorderBrush="{TemplateBinding BorderBrush}" Padding="{TemplateBinding Padding}">
 <ContentPresenter HorizontalAlignment="{TemplateBinding HorizontalContentAlignment}" VerticalAlignment="Center" RecognizesAccessKey="True"/>
 </Border><Border x:Name="glow" Background="Transparent" CornerRadius="9" IsHitTestVisible="False"/></Grid>
 <ControlTemplate.Triggers>
 <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="glow" Property="Background" Value="#132360B8"/></Trigger>
 <Trigger Property="IsPressed" Value="True"><Setter TargetName="glow" Property="Background" Value="#272360B8"/></Trigger>
 <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="glow" Property="BorderBrush" Value="#4884EA"/><Setter TargetName="glow" Property="BorderThickness" Value="2"/></Trigger>
 <Trigger Property="IsEnabled" Value="False"><Setter Property="Opacity" Value="0.52"/></Trigger>
 </ControlTemplate.Triggers></ControlTemplate>
 """);
    public static Button B(string title, Action action, string glyph = "", string role = "quiet")
    {
        bool solid = role == "main", line = role == "line", tint = role == "tint";
        string fg = solid ? "#FFFFFF" : tint ? Blue : role == "warn" ? "#A03443" : Dim;
        var b = new Button
        {
            HorizontalAlignment = HorizontalAlignment.Stretch,
            VerticalAlignment = VerticalAlignment.Center,
            MinWidth = 0,
            MinHeight = 0,
            Foreground = Ui.Brush(fg),
            BorderThickness = new(line ? 1 : 0),
            BorderBrush = Ui.Brush("#D6E0EE"),
            Template = ButtonFace,
            Background = solid ? Ui.Grad("#377AF0", "#2462D5") : Ui.Brush(line ? "#FFFFFF" : tint ? "#E7F0FF" : "#00000000"),
            Padding = new(title.Length == 0 ? 8 : 11, 7, title.Length == 0 ? 8 : 11, 7),
            FontSize = 13,
            Margin = new(2),
            Cursor = Cursors.Hand,
            HorizontalContentAlignment = HorizontalAlignment.Center
        };
        var horizontal = new StackPanel { Orientation = Orientation.Horizontal };
        if (glyph.Length > 0)
        {
            var g = Ui.Glyph(glyph, 15, fg);
            g.Margin = new(0, 0, title.Length == 0 ? 0 : 7, 0);
            horizontal.Children.Add(g);
        }
        if (title.Length > 0)
            horizontal.Children.Add(T(title, 13, fg, solid || tint));
        b.Content = horizontal;
        b.Click += (_, _) => action();
        System.Windows.Automation.AutomationProperties.SetName(b, title);
        return b;
    }
    public static void ShowMenu(Button b, params (string, Action)[] actions)
    {
        var menu = new ContextMenu { PlacementTarget = b, Placement = System.Windows.Controls.Primitives.PlacementMode.Bottom };
        foreach (var (title, fn) in actions)
            menu.Items.Add(Ui.Option(title, fn));
        menu.IsOpen = true;
    }
    public static CheckBox Check(bool toggle = false)
    {
        return new CheckBox { Style = new Style(typeof(CheckBox)), MinWidth = 0, MinHeight = 0, Height = 30, Width = 30, HorizontalAlignment = HorizontalAlignment.Center, Template = toggle ? Switch : Mark, VerticalAlignment = VerticalAlignment.Center, Cursor = Cursors.Hand };
    }
    internal static readonly ControlTemplate Mark = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
 <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="CheckBox">
 <Grid Background="Transparent" Height="30" Width="30"><Border x:Name="box" Width="17" Height="17" Background="White" CornerRadius="5" BorderBrush="#B6C4D5" BorderThickness="1">
 <Path x:Name="tick" Data="M0,4 L3,7 L10,0" Stroke="White" StrokeThickness="1.9" HorizontalAlignment="Center" VerticalAlignment="Center" Visibility="Collapsed" StrokeStartLineCap="Round" StrokeEndLineCap="Round" StrokeLineJoin="Round"/>
 </Border></Grid>
 <ControlTemplate.Triggers>
 <Trigger Property="IsChecked" Value="True"><Setter TargetName="box" Property="Background" Value="#286CE2"/><Setter TargetName="box" Property="BorderBrush" Value="#286CE2"/><Setter TargetName="tick" Property="Visibility" Value="Visible"/></Trigger>
 <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="box" Property="BorderBrush" Value="#2770DA"/></Trigger>
 <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="box" Property="BorderBrush" Value="#002458"/><Setter TargetName="box" Property="BorderThickness" Value="2"/></Trigger>
 </ControlTemplate.Triggers></ControlTemplate>
 """);
    internal static readonly ControlTemplate Switch = (ControlTemplate)System.Windows.Markup.XamlReader.Parse("""
 <ControlTemplate xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" TargetType="CheckBox">
 <Border Width="38" Height="22" CornerRadius="11" Background="#B0BDD0" x:Name="track"><Ellipse x:Name="knob" Width="16" Height="16" Fill="White" Margin="3,0" HorizontalAlignment="Left"/></Border>
 <ControlTemplate.Triggers><Trigger Property="IsChecked" Value="True"><Setter TargetName="track" Property="Background" Value="#2A6BE0"/><Setter TargetName="knob" Property="HorizontalAlignment" Value="Right"/></Trigger>
 <Trigger Property="IsKeyboardFocused" Value="True"><Setter TargetName="track" Property="BorderBrush" Value="#183564"/><Setter TargetName="track" Property="BorderThickness" Value="1"/></Trigger></ControlTemplate.Triggers></ControlTemplate>
 """);
}
