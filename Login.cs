namespace GridDesk;

static class Login
{
    public static readonly string Link = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.Startup), "GridDesk.lnk");
    public static bool Enabled => File.Exists(Link);
    internal static Config? ReadSettings(string path)
    {
        Exception? failure = null;
        foreach (string candidate in new[] { path, path + ".previous" })
        {
            if (!File.Exists(candidate))
                continue;
            try
            {
                return Config.Load(candidate);
            }
            catch (Exception e) { failure = e; Desktop.Log("设置读取失败 " + e.GetType().Name); }
        }
        if (failure != null)
            throw new InvalidDataException("没有可用的设置或备份", failure);
        return null;
    }
    internal static void Prepare(Config c)
    {
        if (!string.IsNullOrEmpty(c.LoginScene) && c.Scenes.ContainsKey(c.LoginScene))
            c.Current = c.LoginScene;
        c.Applied = true;
    }
    public static void Configure(bool enabled)
    {
        if (Enabled == enabled)
            return;
        var exe = Path.Combine(AppContext.BaseDirectory, "GridDesk.exe");
        dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
        try
        {
            dynamic link = shell.CreateShortcut(Link);
            try
            {
                if (enabled)
                {
                    link.TargetPath = exe;
                    link.Arguments = "--login";
                    link.WorkingDirectory = AppContext.BaseDirectory;
                    link.IconLocation = exe + ",0";
                    link.Description = "GridDesk · 后台自动应用";
                    link.Save();
                }
                else
                {
                    if (!string.Equals((string)link.TargetPath, exe, StringComparison.OrdinalIgnoreCase))
                        throw new IOException("启动项属于其他版本，已保留。");
                    File.Move(Link, Path.Combine(Desktop.Base, "startup-disabled-" + DateTime.UtcNow.Ticks + ".lnk"));
                }
            }
            finally { Marshal.ReleaseComObject(link); }
        }
        finally { Marshal.ReleaseComObject(shell); }
    }
}
