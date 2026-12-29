using Microsoft.Win32.SafeHandles;
namespace GridDesk;

// Windows IFileOperation, one guarded shell request per selection. No direct-delete fallback.
internal static class Recycle
{
    static readonly string MyDesktop = Environment.GetFolderPath(Environment.SpecialFolder.DesktopDirectory);
    internal static bool Eligible(Entry item) => InFolder(item, item.IsDownload ? Catalog.Downloads : MyDesktop);
    static bool InFolder(Entry item, string folder)
    {
        if (!item.IsFile || !item.Id.StartsWith("file:") || string.IsNullOrWhiteSpace(folder))
            return false;
        string path = item.Path;
        if (!item.IsFolder && Catalog.IsPackage(item.Ext) && (item.Group != "安装包" ||
           string.Equals(path, Environment.ProcessPath, StringComparison.OrdinalIgnoreCase)))
            return false;
        return Path.IsPathFullyQualified(path) && !path.StartsWith(@"\\") &&
         string.Equals(Path.GetDirectoryName(Path.GetFullPath(path)), Path.TrimEndingDirectorySeparator(folder), StringComparison.OrdinalIgnoreCase) &&
         Path.GetFileName(path) == item.Name && path.IndexOf(':', 2) < 0 && item.Ext is not (".lnk" or ".url" or ".appref-ms");
    }
    [StructLayout(LayoutKind.Sequential)]
    struct FileData
    {
        public uint Attributes, CreatedLow, CreatedHigh, AccessLow, AccessHigh, WriteLow, WriteHigh, Volume, LengthHigh, LengthLow, Links, IndexHigh, IndexLow;
    }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern SafeFileHandle CreateFileW(string path, uint access, uint share, nint security, uint mode, uint flags, nint template);
    [DllImport("kernel32.dll", SetLastError = true)]
    static extern bool GetFileInformationByHandle(SafeFileHandle handle, out FileData info);
    readonly record struct Stamp(uint Volume, uint IndexHigh, uint IndexLow, uint WriteHigh, uint WriteLow, uint LengthHigh, uint LengthLow);
    static Stamp Inspect(Entry item, string folder)
    {
        if (!InFolder(item, folder))
            throw new InvalidOperationException("只支持个人桌面及下载目录顶层的普通文件和文件夹。");
        var path = Path.GetFullPath(item.Path);
        var disk = new DriveInfo(Path.GetPathRoot(path)!);
        if (disk.DriveType != DriveType.Fixed)
            throw new InvalidOperationException("该位置不支持可靠回收，请在资源管理器中处理。");
        const FileAttributes reject = FileAttributes.ReparsePoint | FileAttributes.System | FileAttributes.Hidden;
        using var handle = CreateFileW(path, 0x80, 7, 0, 3, 0x00200000 | (item.IsFolder ? 0x02000000u : 0u), 0);
        if (handle.IsInvalid || !GetFileInformationByHandle(handle, out var data))
            throw new IOException("文件已移动、被占用或无法访问，请刷新后重试。");
        var attr = (FileAttributes)data.Attributes;
        if (attr.HasFlag(FileAttributes.Directory) != item.IsFolder || (attr & reject) != 0 || !item.IsFolder && attr.HasFlag(FileAttributes.ReadOnly))
            throw new InvalidOperationException("该文件是链接、只读文件或受保护文件，请在资源管理器中处理。");
        if (Catalog.Parse(path, true)?.Id != item.Id)
            throw new IOException("文件已经更换，请重新选择。");
        return new(data.Volume, data.IndexHigh, data.IndexLow, data.WriteHigh, data.WriteLow, data.LengthHigh, data.LengthLow);
    }
    internal static Entry[] Request(Entry[] batch, nint owner, Func<bool> confirm) => Run(batch, MyDesktop, owner, confirm);
    static Entry[] Run(Entry[] batch, string root, nint owner, Func<bool> confirm)
    {
        var files = batch.DistinctBy(x => x.Path, StringComparer.OrdinalIgnoreCase).ToArray();
        if (files.Length == 0)
            return [];
        Stamp Read(Entry e)
        {
            try
            {
                return Inspect(e, e.IsDownload ? Catalog.Downloads : root);
            }
            catch (Exception ex) { throw new IOException($"“{e.Name}”无法回收。{ex.Message}", ex); }
        }
        var stamps = files.ToDictionary(f => f, Read);
        if (!confirm())
            return [];
        foreach (var f in files)
        if (Read(f) != stamps[f])
            throw new IOException($"“{f.Name}”在确认期间发生了变化，本次操作已取消。");
        return Send(files, owner, f => Read(f) == stamps[f]);
    }

    [ComImport, Guid("947AAB5F-0A5C-4C13-B4D6-4BF7836FC9F8"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    interface IOperation
    {
        void Advise(); void Unadvise(); void SetOperationFlags(uint flags);
        void SetProgressMessage(); void SetProgressDialog(); void SetProperties(); void SetOwnerWindow(nint owner);
        void ApplyPropertiesToItem(); void ApplyPropertiesToItems(); void RenameItem(); void RenameItems();
        void MoveItem(); void MoveItems(); void CopyItem(); void CopyItems();
        void DeleteItem(nint item, [MarshalAs(UnmanagedType.Interface)] IRecycleSink sink);
        void DeleteItems(); void NewItem(); [PreserveSig] int PerformOperations();
        void GetAnyOperationsAborted([MarshalAs(UnmanagedType.Bool)] out bool aborted);
    }
    [DllImport("shell32.dll", CharSet = CharSet.Unicode, ExactSpelling = true, PreserveSig = false)]
    static extern void SHCreateItemFromParsingName(string path, nint context, ref Guid iid, out nint item);
    static Entry[] Send(Entry[] files, nint owner, Func<Entry, bool> unchanged)
    {
        var type = Type.GetTypeFromCLSID(new Guid("3AD05575-8857-4850-9277-11B85BDB8E09"), true)!;
        var operation = (IOperation)Activator.CreateInstance(type)!;
        var guards = new Dictionary<Entry, RecycleGuard>();
        try
        {
            Guid iid = new("43826D1E-E718-42EE-BC55-A1E261C37BFE");

            const uint recycleOnly = 0x80000, addUndo = 0x20000000, earlyFailure = 0x100000, noErrorUI = 0x400,
             noConnected = 0x2000, warnPermanent = 0x4000, silent = 4;
            operation.SetOperationFlags(recycleOnly | addUndo | earlyFailure | noErrorUI | noConnected | warnPermanent | silent);
            if (owner != 0)
                operation.SetOwnerWindow(owner);
            foreach (var file in files)
            {
                SHCreateItemFromParsingName(file.Path, 0, ref iid, out var item);
                try
                {
                    var guard = new RecycleGuard(() => unchanged(file));
                    guards[file] = guard;
                    operation.DeleteItem(item, guard);
                }
                finally { Marshal.Release(item); }
            }
            int hr = operation.PerformOperations();
            operation.GetAnyOperationsAborted(out var aborted);
            var done = guards.Where(pair => pair.Value.Approved && !pair.Value.Refused && pair.Value.Result >= 0 && !Path.Exists(pair.Key.Path)).Select(p => p.Key).ToArray();
            if (done.Length > 0)
                return done;
            if (guards.Values.Any(g => g.Refused))
                throw new IOException("文件已变化，或 Windows 无法确认能移到回收站，已停止操作。");
            if (aborted || hr == unchecked((int)0x800704C7))
                return [];
            if (hr < 0)
                Marshal.ThrowExceptionForHR(hr);
            throw new IOException("未能确认回收成功。请检查文件是否被占用，或在资源管理器中查看。");
        }
        finally { GC.KeepAlive(guards); Marshal.FinalReleaseComObject(operation); }
    }
}

// IFileOperationProgressSink, shobjidl_core.h. Reject operations without
// TSF_DELETE_RECYCLE_IF_POSSIBLE before the shell acts on the item.
[ComVisible(true), Guid("04B0F1A7-9490-44BC-96E1-4296A31252E2"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface IRecycleSink
{
    [PreserveSig] int StartOperations(); [PreserveSig] int FinishOperations(int hr);
    [PreserveSig] int PreRenameItem(uint f, nint a, nint b); [PreserveSig] int PostRenameItem(uint f, nint a, nint b, int hr, nint r);
    [PreserveSig] int PreMoveItem(uint f, nint a, nint b, nint c); [PreserveSig] int PostMoveItem(uint f, nint a, nint b, nint c, int hr, nint r);
    [PreserveSig] int PreCopyItem(uint f, nint a, nint b, nint c); [PreserveSig] int PostCopyItem(uint f, nint a, nint b, nint c, int hr, nint r);
    [PreserveSig] int PreDeleteItem(uint f, nint item); [PreserveSig] int PostDeleteItem(uint f, nint item, int hr, nint result);
    [PreserveSig] int PreNewItem(uint f, nint a, nint b); [PreserveSig] int PostNewItem(uint f, nint a, nint b, nint c, uint attrib, int hr, nint r);
    [PreserveSig] int UpdateProgress(uint total, uint done); [PreserveSig] int ResetTimer(); [PreserveSig] int PauseTimer(); [PreserveSig] int ResumeTimer();
}
[ComVisible(true), ClassInterface(ClassInterfaceType.None)]
public sealed class RecycleGuard : IRecycleSink
{
    const int Abort = unchecked((int)0x80004004);
    readonly Func<bool> valid;
    internal RecycleGuard(Func<bool> check) => valid = check;
    internal bool Refused, Approved;
    internal int Result = Abort;
    public int PreDeleteItem(uint f, nint item)
    {
        try
        {
            if ((f & 0x80) != 0 && valid())
            {
                Approved = true;
                return 0;
            }
        }
        catch { }
        Refused = true;
        return Abort;
    }
    public int PostDeleteItem(uint f, nint item, int hr, nint result)
    {
        Result = hr;
        return 0;
    }
    public int StartOperations() => 0; public int FinishOperations(int hr) => 0;
    public int PreRenameItem(uint f, nint a, nint b) => Abort; public int PostRenameItem(uint f, nint a, nint b, int hr, nint r) => 0;
    public int PreMoveItem(uint f, nint a, nint b, nint c) => Abort; public int PostMoveItem(uint f, nint a, nint b, nint c, int hr, nint r) => 0;
    public int PreCopyItem(uint f, nint a, nint b, nint c) => Abort; public int PostCopyItem(uint f, nint a, nint b, nint c, int hr, nint r) => 0;
    public int PreNewItem(uint f, nint a, nint b) => Abort; public int PostNewItem(uint f, nint a, nint b, nint c, uint attrib, int hr, nint r) => 0;
    public int UpdateProgress(uint total, uint done) => 0; public int ResetTimer() => 0; public int PauseTimer() => 0; public int ResumeTimer() => 0;
}
