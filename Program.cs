namespace GridDesk;

internal static class Program
{
    [STAThread]
    public static int Main(string[] args)
    {
        string mode = args.FirstOrDefault() ?? "";
        try
        {
            if (mode == "--guard")
                return Desktop.Guard(args[1]);
            if (mode == "--recover" || mode == "--stop")
            {
                if (EventWaitHandle.TryOpenExisting(Desktop.Key + "Stop", out var ev))
                {
                    ev.Set();
                    return 0;
                }
                bool ok = Desktop.Restore();
                if (mode == "--recover")
                    MessageBox.Show(ok ? "没有待恢复的会话。原有 Windows 桌面保持不变。" : "未能还原，请检查桌面右键菜单中的“查看 → 显示桌面图标”。", "GridDesk");
                return ok ? 0 : 2;
            }

            using var instance = new Mutex(true, Desktop.Key + "App", out var created);
            if (!created)
            {
                if (args.Contains("--login") || mode != "" && mode != "--manage")
                    return 0;
                if (EventWaitHandle.TryOpenExisting(Desktop.Key + "Open", out var show))
                    show.Set();
                return 1;
            }
            return Run(args);
        }
        catch (Exception ex) { Desktop.Log(ex.ToString()); Console.Error.WriteLine(ex); if (mode == "" || mode == "--recover" || mode == "--manage") MessageBox.Show(ex.Message, "GridDesk"); return 17; }
    }
    static int Run(string[] args)
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
        using var host = new Host(app);
        app.Startup += (_, _) => host.Start(args.Contains("--manage"), args.Contains("--login"));
        app.SessionEnding += (_, _) => host.Exit();
        app.DispatcherUnhandledException += (_, e) => { Desktop.Log(e.Exception.ToString()); e.Handled = true; host.Exit(); };
        return app.Run();
    }
}
