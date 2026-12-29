using Microsoft.Win32;
using System.Text.RegularExpressions;
using System.Security.Cryptography;
using System.Text;

namespace GridDesk;

internal static class Catalog
{
    public static string[] Desktops => new[] { Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory), Environment.GetFolderPath(Environment.SpecialFolder.CommonDesktopDirectory) }.Where(Directory.Exists).Distinct().ToArray();
    [System.Runtime.InteropServices.DllImport("shell32.dll")]
    static extern int SHGetKnownFolderPath(ref Guid id, uint flags, nint token, out nint path);
    static string FindDownloads()
    {
        var id = new Guid("374DE290-123F-4565-9164-39C4925E467B");
        if (SHGetKnownFolderPath(ref id, 0, 0, out var p) != 0)
            return "";
        try
        {
            string path = Marshal.PtrToStringUni(p) ?? "";
            return path.StartsWith(@"\\") || Desktops.Contains(path, StringComparer.OrdinalIgnoreCase) ? "" : path;
        }
        finally { Marshal.FreeCoTaskMem(p); }
    }
    public static readonly string Downloads = FindDownloads();
    public static string[] Menus => new[] { Environment.GetFolderPath(Environment.SpecialFolder.Programs), Environment.GetFolderPath(Environment.SpecialFolder.CommonPrograms) }.Where(Directory.Exists).Distinct().ToArray();
    static string Hash(string s) => Convert.ToHexString(SHA256.HashData(Encoding.UTF8.GetBytes(s)))[..32];
    static bool Match(string s, string pattern) => Regex.IsMatch(s, pattern, RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
    public static string Classify(string name, string hint) => Selection.Classify(name, hint);
    static bool Noise(string name) => Match(name, @"卸载|解除安装|unins|uninstall|remove |readme|release notes|license|read me|许可证|使用说明|帮助|帮助文档|使用手册|更新日志|update service|updater|安装程序|安装包|repair|visual c\+\+|redistributable|runtime|\.net sdk|windows sdk|^griddesk$|^GridDesk|^pecofence$|^lumadock$|^启动文件夹$|troubleshoot|反馈中心|文档网站|safe mode|report bug|localization reference|skin format reference|^claude-(make|ssh)|^ms-teamsupdate|^copilotapp$|^start-antigravity|^make.*\.pdf|\.chm$|\.dll$|^setup|selfupdate|crashpad|squirrel|notificationhelper|^elevate");
    public static string FileGroup(string p) => Path.GetExtension(p).ToLowerInvariant() switch
    {
        ".markdown" or ".mdx" or ".htm" or ".mhtml" or ".docm" or ".dotx" or ".pptm" or ".pps" or ".ppsx" or ".dps" or ".et" or ".xlsm" or ".odt" or ".odp" or ".ods" or ".pdf" or ".doc" or ".docx" or ".xlsx" or ".xls" or ".ppt" or ".pptx" or ".md" or ".txt" or ".rtf" or ".csv" or ".dta" or ".caj" or ".sav" or ".ipynb" or ".r" or ".py" or ".do" or ".tex" or ".json" or ".wps" or ".html" => "文档",
        ".jpg" or ".jpeg" or ".png" or ".gif" or ".bmp" or ".webp" or ".svg" or ".tiff" => "图片",
        ".zip" or ".rar" or ".7z" or ".gz" or ".tar" => "压缩包",
        _ => "其他文件"
    };
    public static Entry? Parse(string p, bool desktop, bool manual = false)
    {
        try
        {
            if (p.StartsWith(@"\\") || !Path.IsPathFullyQualified(p))
                return null;
            var flags = File.GetAttributes(p);
            if (!manual && (flags & (FileAttributes.Hidden | FileAttributes.System)) != 0)
                return null;
            string ext = Path.GetExtension(p).ToLowerInvariant(), name = Path.GetFileNameWithoutExtension(p);
            bool folder = flags.HasFlag(FileAttributes.Directory);
            if (!folder && (ext is ".crdownload" or ".part" or ".tmp" or ".download" or ".partial"))
                return null;
            if (name.StartsWith("~$") || name.Equals("desktop", StringComparison.OrdinalIgnoreCase) && ext == ".ini")
                return null;
            if (desktop && !manual && !folder && (ext is ".msi" or ".msix" or ".appx" or ".msixbundle" or ".appxbundle"))
                return new("installer:" + Hash(p.ToUpperInvariant() + "|" + File.GetCreationTimeUtc(p).Ticks), Path.GetFileName(p), p, Classify(name, p));
            if (folder || ext is not (".lnk" or ".url" or ".exe" or ".appref-ms"))
            {
                if (!desktop || manual)
                    return null;
                string fileKey = Hash(Path.GetFullPath(p).ToUpperInvariant() + "|" + File.GetCreationTimeUtc(p).Ticks);
                return new("file:" + fileKey, Path.GetFileName(p), p, folder ? "文件夹" : FileGroup(p), true, false, folder);
            }
            if (!manual && Noise(name) && !(desktop && ext == ".exe" && !name.Contains("uninst", StringComparison.OrdinalIgnoreCase)))
                return null;
            string target = p, args = "";
            if (ext == ".lnk")
            {
                dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("WScript.Shell")!)!;
                try
                {
                    dynamic link = shell.CreateShortcut(p);
                    try
                    {
                        string value = link.TargetPath;
                        args = link.Arguments ?? "";
                        if (!string.IsNullOrWhiteSpace(value))
                            target = value;
                    }
                    finally { Marshal.ReleaseComObject(link); }
                }
                finally { Marshal.ReleaseComObject(shell); }
            }
            if (ext == ".url" && new FileInfo(p).Length < 65536)
            {
                string? line = File.ReadLines(p).FirstOrDefault(x => x.StartsWith("URL=", StringComparison.OrdinalIgnoreCase));
                if (line != null)
                    target = line[4..].Trim();
            }
            if (!manual && Noise(Path.GetFileNameWithoutExtension(target)) && !(desktop && ext == ".exe"))
                return null;
            if (!manual && !desktop && ext == ".lnk" && Match(target, @"\.(pdf|chm|txt|rtf|docx?|html?|md)$"))
                return null;
            bool toFolder = ext == ".lnk" && !target.StartsWith(@"\\") && Directory.Exists(target);
            if (toFolder && desktop && !manual)
                return new("file:" + Hash(p.ToUpperInvariant() + "|" + File.GetCreationTimeUtc(p).Ticks), name, p, "文件夹", true, false, true);
            var cat = Classify(name, target);
            var id = "app:" + Hash(target.ToUpperInvariant() + "|" + args);
            bool suggest = desktop || Match(name, @"^(Word|Excel|PowerPoint|WPS Office|Stata.*|RStudio|Visual Studio Code|ArcGIS Pro|QGIS Desktop.*|Zotero|百度网盘|Microsoft Edge|Google Chrome|哔哩哔哩|网易云音乐|FlClash|Everything|ChatGPT|Claude|Codex|DeepSeek Harness|微信|QQ|飞书|腾讯会议|Antigravity|WorkBuddy|ZCode|千问|豆包|Steam|Epic Games Launcher|WeGame|Vortex|Steam\+\+)$");
            return new(id, name, p, cat, false, suggest);
        }
        catch { return null; }
    }
    static IEnumerable<string> Installed()
    {
        foreach (var h in new[] { RegistryHive.LocalMachine, RegistryHive.CurrentUser })
        foreach (var v in new[] { RegistryView.Registry64, RegistryView.Registry32 })
        {
            using var root = RegistryKey.OpenBaseKey(h, v);
            foreach (var key in new[] { @"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths", @"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall" })
            {
                using var list = root.OpenSubKey(key);
                if (list == null)
                    continue;
                foreach (string sub in list.GetSubKeyNames())
                {
                    string? file = null;
                    try
                    {
                        using var entry = list.OpenSubKey(sub);
                        if (entry == null)
                            continue;
                        bool log = key.EndsWith("Uninstall");
                        string? title = entry.GetValue("DisplayName") as string;
                        if (log && (string.IsNullOrWhiteSpace(title) || Noise(title)))
                            continue;
                        var raw = entry.GetValue(log ? "DisplayIcon" : "") as string;
                        if (raw == null)
                            continue;
                        raw = Regex.Replace(raw, @",-?\d+$", "").Trim().Trim('"');
                        if (!raw.EndsWith(".exe", StringComparison.OrdinalIgnoreCase) || raw.StartsWith(@"\\") || !Path.IsPathFullyQualified(raw) || !File.Exists(raw) || raw.Contains(@"\Windows\", StringComparison.OrdinalIgnoreCase))
                            continue;
                        if (log && !title!.Contains(Path.GetFileNameWithoutExtension(raw), StringComparison.OrdinalIgnoreCase))
                            continue;
                        file = raw;
                    }
                    catch { }
                    if (file != null)
                        yield return file;
                }
            }
        }
    }
    internal static Entry? Download(string path)
    {
        try
        {
            var a = File.GetAttributes(path);
            if ((a & (FileAttributes.Hidden | FileAttributes.System | FileAttributes.ReparsePoint)) != 0)
                return null;
            string ext = Path.GetExtension(path).ToLowerInvariant(), name = Path.GetFileName(path);
            if (!a.HasFlag(FileAttributes.Directory))
            {
                if (ext is ".lnk" or ".url" or ".appref-ms" or ".scf")
                    return null;
                if (ext is ".exe" or ".msi" or ".msix" or ".appx" or ".msixbundle" or ".appxbundle" or ".com")
                {
                    var app = Path.GetFileNameWithoutExtension(path);
                    return new("download:" + Hash(path.ToUpperInvariant() + "|" + File.GetCreationTimeUtc(path).Ticks), name, path, Classify(app, path), IsDownload: true);
                }
            }
            return Parse(path, true) is Entry file ? file with
            {
                IsDownload = true,
                Modified = File.GetLastWriteTimeUtc(path).Ticks
            } : null;
        }
        catch { return null; }
    }
    public static Entry[] Scan(IEnumerable<string> manual, bool downloads = false)
    {
        Dictionary<string, Entry> index = [];
        HashSet<string> usedNames = new(StringComparer.OrdinalIgnoreCase);
        void Include(Entry? e)
        {
            if (e == null)
                return;
            if (index.TryAdd(e.Id, e) && !e.IsFile && !e.IsDownload)
                usedNames.Add(e.Name);
        }
        foreach (var path in Desktops)
        {
            foreach (string p in Directory.GetFileSystemEntries(path))
                Include(Parse(p, true));
        }
        if (downloads && Directory.Exists(Downloads))
        {
            try
            {
                foreach (string p in Directory.EnumerateFileSystemEntries(Downloads))
                    Include(Download(p));
            }
            catch (Exception ex) when (ex is IOException or UnauthorizedAccessException) { Desktop.Log("无法读取下载目录。"); }
        }
        foreach (string src in manual)
            Include(Parse(src, false, true));
        foreach (string path in Menus)
        {
            var opts = new EnumerationOptions { RecurseSubdirectories = true, IgnoreInaccessible = true, AttributesToSkip = FileAttributes.Hidden | FileAttributes.System | FileAttributes.ReparsePoint };
            foreach (var p in Directory.EnumerateFiles(path, "*", opts))
                Include(Parse(p, false));
        }
        foreach (string p in Installed())
        if (!usedNames.Contains(Path.GetFileNameWithoutExtension(p)))
            Include(Parse(p, false));
        try
        {
            dynamic shell = Activator.CreateInstance(Type.GetTypeFromProgID("Shell.Application")!)!;
            try
            {
                dynamic folder = shell.NameSpace("shell:AppsFolder");
                foreach (dynamic item in folder.Items())
                {
                    try
                    {
                        string name = item.Name, app = item.Path;
                        if (string.IsNullOrWhiteSpace(name) || string.IsNullOrWhiteSpace(app) || !app.Contains('!') || usedNames.Contains(name) || Noise(name))
                            continue;
                        var cat = Classify(name, app);
                        Include(new Entry("pkg:" + Hash(app), name, "shell:AppsFolder\\" + app, cat, false, Match(name, "^(ChatGPT|Claude|Codex|微信|QQ)$")));
                    }
                    catch { }
                    finally { Marshal.ReleaseComObject(item); }
                }
            }
            finally { Marshal.ReleaseComObject(shell); }
        }
        catch { Desktop.Log("Windows 应用目录暂不可用"); }
        return index.Values.ToArray();
    }
    public static Task<Entry[]> ScanAsync(string[] extra, bool downloads = false)
    {
        var result = new TaskCompletionSource<Entry[]>(TaskCreationOptions.RunContinuationsAsynchronously);
        var thread = new Thread(() => { try { result.SetResult(Scan(extra, downloads)); } catch (Exception ex) { result.SetException(ex); } }) { IsBackground = true };
        thread.SetApartmentState(ApartmentState.STA);
        thread.Start();
        return result.Task;
    }
}
