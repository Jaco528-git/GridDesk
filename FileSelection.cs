namespace GridDesk;

// One selection for all file cards in the current desktop. Only the card
// that starts a marquee captures the mouse. No desktop-wide input hooks.
internal sealed class FileSelection
{
    sealed record View(Grid Host, Canvas Overlay, Border[] Cells, TextBlock Name, string Caption);
    readonly List<View> views = [];
    readonly HashSet<Border> selected = [];
    HashSet<Border> initial = [];
    Grid? origin;
    Point anchor;
    bool moved;
    internal int Count => selected.Count;
    internal bool Active => origin != null;
    internal Entry[] Files => selected.Select(b => (Entry)b.Tag).OrderBy(f => f.Name, StringComparer.CurrentCultureIgnoreCase).ToArray();
    internal bool Contains(Border b) => selected.Contains(b);
    static bool Allowed(Border b) => b.Tag is Entry e && Recycle.Eligible(e);
    static Rect OnScreen(FrameworkElement e) => new(e.PointToScreen(new Point()), e.PointToScreen(new(e.ActualWidth, e.ActualHeight)));
    internal void Paint(Border b)
    {
        bool on = Contains(b);
        b.Background = on ? Fill : b.IsMouseOver ? Hover : Brushes.Transparent;
        b.BorderBrush = on ? Edge : Brushes.Transparent;
    }
    static readonly Brush Fill = Ui.Brush("#80518DEF"), Edge = Ui.Brush("#F2B8DFFF"), Hover = Ui.Brush("#25FFFFFF");
    void Replace(IEnumerable<Border> cells)
    {
        var next = cells.ToHashSet();
        if (selected.SetEquals(next))
            return;
        var changed = selected.ToHashSet();
        changed.SymmetricExceptWith(next);
        selected.Clear();
        selected.UnionWith(next);
        foreach (var b in changed)
            Paint(b);
        foreach (var v in views)
        {
            int n = v.Cells.Count(Contains);
            v.Name.Text = n > 0 && Count > 1 ? "已选 " + n + " 项" : v.Caption;
        }
    }
    internal void Clear()
    {
        if (Active)
            End(false);
        Replace([]);
    }
    internal void Select(Border? b, bool control = false, bool right = false)
    {
        if (b == null)
        {
            Clear();
            return;
        }
        if (right && Contains(b))
            return;
        if (!control || !Allowed(b))
        {
            Replace([b]);
            return;
        }
        var next = selected.Where(Allowed).ToHashSet();
        if (!next.Add(b))
            next.Remove(b);
        Replace(next);
    }
    internal void Start(Grid host, Point point, bool control)
    {
        if (Active)
            return;
        origin = host;
        anchor = point;
        moved = false;
        initial = control ? selected.Where(Allowed).ToHashSet() : [];
        Replace(initial);
    }
    internal void Update(Point current)
    {
        if (origin == null)
            return;
        if (!moved && (current - anchor).Length < 4)
            return;
        moved = true;
        var bounds = new Rect(anchor, current);
        var next = initial.ToHashSet();
        foreach (var v in views)
        {
            if (!v.Host.IsVisible || PresentationSource.FromVisual(v.Host) == null)
                continue;
            v.Overlay.Children.Clear();
            var clip = Rect.Intersect(bounds, OnScreen(v.Host));
            if (clip.IsEmpty || clip.Width < 1 || clip.Height < 1)
                continue;
            var local = new Rect(v.Overlay.PointFromScreen(clip.TopLeft), v.Overlay.PointFromScreen(clip.BottomRight));
            var highlight = new Border
            {
                BorderThickness = new Thickness(1),
                BorderBrush = Ui.Brush("#C1E3FF"),
                Background = Ui.Brush("#333DA1FF"),
                Width = local.Width,
                Height = local.Height
            };
            Canvas.SetLeft(highlight, local.X);
            Canvas.SetTop(highlight, local.Y);
            v.Overlay.Children.Add(highlight);
            foreach (var b in v.Cells)
            {
                if (!Allowed(b) || !b.IsVisible || b.ActualWidth <= 0 || b.ActualHeight <= 0)
                    continue;
                var hit = OnScreen(b);
                // Use the visible icon/label region rather than the whole padded tile.
                hit.Inflate(-Math.Min(hit.Width * .12, 14), -Math.Min(hit.Height * .07, 8));
                if (!hit.IsEmpty && hit.IntersectsWith(clip) && !next.Add(b))
                    next.Remove(b);
            }
        }
        Replace(next);
    }
    internal void End(bool cancel)
    {
        var host = origin;
        if (host == null)
            return;
        origin = null;
        if (cancel)
            Replace(initial);
        initial.Clear();
        foreach (var v in views)
            v.Overlay.Children.Clear();
        if (host.IsMouseCaptured)
            host.ReleaseMouseCapture();
    }
    internal void Attach(Card owner, Grid host, Canvas overlay, Grid content, ScrollViewer scroll, TextBlock name)
    {
        var cells = content.Children.OfType<Border>().ToArray();
        var v = new View(host, overlay, cells, name, name.Text);
        views.Add(v);
        owner.Closed += (_, _) =>
        {
            if (Active)
                End(true);
            views.Remove(v);
            Replace(selected.Except(cells));
        };
        host.Focusable = true;
        host.Background = Brushes.Transparent;
        host.PreviewMouseLeftButtonDown += (_, e) =>
        {
            if (Active)
                return;
            if (scroll.ComputedVerticalScrollBarVisibility == Visibility.Visible && e.GetPosition(scroll).X >= scroll.ActualWidth - SystemParameters.VerticalScrollBarWidth)
                return;
            var cell = cells.FirstOrDefault(c => c.IsMouseOver);
            if (cell != null)
            {
                if (cell.Tag is not Entry item || !Card.FileModeFor(item))
                    return;
                var at = e.GetPosition(cell);
                if (at.X > 7 && at.X < cell.ActualWidth - 7 && at.Y > 4 && at.Y < cell.ActualHeight - 4)
                    return;
            }
            host.Focus();
            if (!host.CaptureMouse())
                return;
            Start(host, host.PointToScreen(e.GetPosition(host)), Keyboard.Modifiers.HasFlag(ModifierKeys.Control));
            e.Handled = true;
        };
        host.MouseMove += (_, e) =>
        {
            if (origin != host)
                return;
            if (e.LeftButton != MouseButtonState.Pressed)
            {
                End(false);
                return;
            }
            Update(host.PointToScreen(e.GetPosition(host)));
            e.Handled = true;
        };
        host.MouseLeftButtonUp += (_, e) => { if (origin == host) { Update(host.PointToScreen(e.GetPosition(host))); End(false); e.Handled = true; } };
        host.LostMouseCapture += (_, _) => { if (origin == host) End(true); };
    }
}
