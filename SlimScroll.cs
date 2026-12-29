using System.Windows.Controls.Primitives;
using System.Windows.Markup;
namespace GridDesk;

internal static class SlimScroll
{
    // Keep a forgiving hit area even when the visible thumb is thin.
    static ControlTemplate ThumbTrack(string idle, string hover, string rail) => (ControlTemplate)XamlReader.Parse("""
 <ControlTemplate TargetType="ScrollBar" xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml">
  <Grid Background="Transparent" Margin="0,4">
   <Grid.Resources>
    <ControlTemplate x:Key="page" TargetType="RepeatButton"><Border Background="Transparent"/></ControlTemplate>
   </Grid.Resources>
   <Border Background="RAIL" CornerRadius="2" Width="3" Margin="0,1"/>
   <Track x:Name="PART_Track" Orientation="Vertical" IsDirectionReversed="True" Focusable="False">
    <Track.DecreaseRepeatButton><RepeatButton Focusable="False" Command="ScrollBar.PageUpCommand" Template="{StaticResource page}"/></Track.DecreaseRepeatButton>
    <Track.Thumb>
     <Thumb Cursor="Hand" Focusable="False">
      <Thumb.Template>
       <ControlTemplate TargetType="Thumb">
        <Border Background="Transparent"><Border x:Name="grip" CornerRadius="4" Width="4" Background="IDLE"/></Border>
        <ControlTemplate.Triggers>
         <Trigger Property="IsMouseOver" Value="True"><Setter TargetName="grip" Property="Background" Value="HOVER"/><Setter TargetName="grip" Property="Width" Value="6"/></Trigger>
         <Trigger Property="IsDragging" Value="True"><Setter TargetName="grip" Property="Background" Value="HOVER"/><Setter TargetName="grip" Property="Width" Value="6"/></Trigger>
        </ControlTemplate.Triggers>
       </ControlTemplate>
      </Thumb.Template>
     </Thumb>
    </Track.Thumb>
    <Track.IncreaseRepeatButton><RepeatButton Focusable="False" Command="ScrollBar.PageDownCommand" Template="{StaticResource page}"/></Track.IncreaseRepeatButton>
   </Track>
  </Grid>
 </ControlTemplate>
 """.Replace("RAIL", rail).Replace("IDLE", idle).Replace("HOVER", hover));
    static readonly ControlTemplate Glass = ThumbTrack("#A0E9F3FF", "#FFFFFFFF", "#22F2F8FF");
    static readonly ControlTemplate Paper = ThumbTrack("#A2B6CF", "#557AA7", "#EDF2F8");
    static ScrollViewer? Find(DependencyObject root)
    {
        if (root is ScrollViewer sv)
            return sv;
        for (int n = 0; n < VisualTreeHelper.GetChildrenCount(root); n++)
            if (Find(VisualTreeHelper.GetChild(root, n)) is ScrollViewer child)
                return child;
        return null;
    }
    internal static void Install(FrameworkElement owner, bool glass)
    {
        void Attach()
        {
            if (Find(owner) is not ScrollViewer sv)
                return;
            sv.ApplyTemplate();
            if (sv.Template.FindName("PART_VerticalScrollBar", sv) is not ScrollBar bar)
                return;
            if (bar.Template == (glass ? Glass : Paper))
                return;
            bar.MinWidth = 0;
            bar.Width = 12;
            bar.Margin = new(0);
            bar.Template = glass ? Glass : Paper;
            bar.ApplyTemplate();
            if (bar.Template.FindName("PART_Track", bar) is not Track track)
                return;
            void FitThumb()
            {
                double h = track.ActualHeight;
                if (h < 2 || sv.ScrollableHeight <= 0)
                    return;
                // Keep the hit target usable on long lists. Scroll offsets still use the full content range.
                double min = Math.Min(22, h * .42);
                track.ViewportSize = Math.Max(sv.ViewportHeight, sv.ScrollableHeight * min / (h - min));
            }
            track.SizeChanged += (_, _) => FitThumb();
            sv.ScrollChanged += (_, e) => { if (e.ExtentHeightChange != 0 || e.ViewportHeightChange != 0) FitThumb(); };
            FitThumb();
        }
        if (owner is ScrollViewer)
            Attach();
        owner.Loaded += (_, _) => Attach();
    }
}
