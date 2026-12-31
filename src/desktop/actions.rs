//! Shell actions are driven only by direct interaction with live items.
//! Neither the CLI nor externally authored JSON plans can reach this module.
use super::{
    DResult,
    data::{Item, launchable},
    wide,
};
use griddesk_preview::{Kind, Source, scan};
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use windows::{
    Win32::{
        Foundation::*,
        Storage::FileSystem::*,
        System::Com::*,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{Error, HRESULT, PCWSTR, Ref, Result, implement, w},
};

pub fn tell(text: &str) {
    let msg = wide(text);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(msg.as_ptr()),
            w!("GridDesk"),
            MB_ICONINFORMATION | MB_SETFOREGROUND,
        );
    }
}
fn confirm(text: &str) -> bool {
    let msg = wide(text);
    unsafe {
        MessageBoxW(
            None,
            PCWSTR(msg.as_ptr()),
            w!("GridDesk · 确认操作"),
            MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2 | MB_SETFOREGROUND,
        ) == IDYES
    }
}
pub fn open(item: &Item, locate: bool) -> DResult<()> {
    if item.kind.is_some() {
        let p = Path::new(&item.path);
        let src = item.source.ok_or("文件来源缺失")?;
        if p.parent() != Some(scan::known(src)?.as_path()) || !p.exists() {
            return Err("找不到原文件，请刷新桌面。".into());
        }
        if !locate
            && item.kind != Some(Kind::Folder)
            && matches!(
                griddesk_preview::ext(&item.path).as_str(),
                "exe"
                    | "appx"
                    | "msi"
                    | "msix"
                    | "bat"
                    | "com"
                    | "cmd"
                    | "js"
                    | "vbs"
                    | "ps1"
                    | "reg"
                    | "lnk"
                    | "url"
                    | "scr"
                    | "appref-ms"
            )
            && !confirm(&format!(
                "确认打开此程序或链接？\n\n{}\n\n请先确认来源可信。",
                item.path
            ))
        {
            return Ok(());
        }
    } else if !launchable(&item.path) {
        return Err("没有找到该应用的启动入口，请刷新。".into());
    }
    let path = wide(&item.path);
    unsafe {
        if locate {
            let mut pidl = std::ptr::null_mut();
            SHParseDisplayName(PCWSTR(path.as_ptr()), None, &mut pidl, 0, None)?;
            let res = SHOpenFolderAndSelectItems(pidl, None, 0);
            CoTaskMemFree(Some(pidl.cast()));
            res?;
        } else {
            let work = if item.id.starts_with("portable:") {
                Some(wide(&super::portable::working_dir(&item.path)?))
            } else {
                None
            };
            let rc = ShellExecuteW(
                None,
                w!("open"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                work.as_ref().map_or(PCWSTR::null(), |w| PCWSTR(w.as_ptr())),
                SW_SHOWNORMAL,
            );
            if rc.0 as isize <= 32 {
                return Err("Windows 无法打开这个项目，请检查文件或默认应用。".into());
            }
        }
    }
    Ok(())
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Identity {
    volume: u32,
    index: u64,
    size: u64,
    modified: u64,
    created: u64,
}
pub(super) fn stamped_id(item: &Item) -> String {
    if let Ok(v) = identity(item) {
        format!("{}#{}-{}-{}", item.id, v.volume, v.index, v.created)
    } else {
        format!("{}#unverified", item.id)
    }
}
fn identity(item: &Item) -> DResult<Identity> {
    let src = item.source.ok_or("只能回收桌面或下载中的真实文件")?;
    if !matches!(src, Source::Desktop | Source::Downloads)
        || matches!(item.kind, None | Some(Kind::Shortcut))
    {
        return Err("此项目不允许回收".into());
    }
    let root = scan::known(src)?;
    #[cfg(test)]
    let root = QA_ROOT.with(|r| r.borrow().clone()).unwrap_or(root);
    let path = Path::new(&item.path);
    if path.parent() != Some(root.as_path())
        || path.file_name().and_then(|n| n.to_str()) != Some(item.title.as_str())
    {
        return Err("原始位置已变化，请刷新".into());
    }
    let name = wide(&item.path);
    unsafe {
        let h = CreateFileW(
            PCWSTR(name.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )?;
        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let ok = GetFileInformationByHandle(h, &mut info);
        let _ = CloseHandle(h);
        ok?;
        if info.dwFileAttributes
            & (FILE_ATTRIBUTE_REPARSE_POINT.0
                | FILE_ATTRIBUTE_SYSTEM.0
                | FILE_ATTRIBUTE_HIDDEN.0
                | FILE_ATTRIBUTE_OFFLINE.0)
            != 0
            || (info.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY.0 != 0)
                != (item.kind == Some(Kind::Folder))
        {
            return Err("拒绝回收链接、系统文件或类型已变化的对象".into());
        }
        let pair = |a: u32, b: u32| (u64::from(a) << 32) | u64::from(b);
        let time = |v: FILETIME| pair(v.dwHighDateTime, v.dwLowDateTime);
        if let Some((_, expected)) = item.id.split_once('#')
            && expected
                != format!(
                    "{}-{}-{}",
                    info.dwVolumeSerialNumber,
                    pair(info.nFileIndexHigh, info.nFileIndexLow),
                    time(info.ftCreationTime)
                )
        {
            return Err("同名文件已经更换，请刷新后重新选中。".into());
        }
        Ok(Identity {
            volume: info.dwVolumeSerialNumber,
            index: pair(info.nFileIndexHigh, info.nFileIndexLow),
            size: pair(info.nFileSizeHigh, info.nFileSizeLow),
            modified: time(info.ftLastWriteTime),
            created: time(info.ftCreationTime),
        })
    }
}
// A recycled item (including a whole folder) can complete without enumerating children.
fn completed(hr: HRESULT) -> bool {
    hr == S_OK || hr == COPYENGINE_S_DONT_PROCESS_CHILDREN
}
#[implement(IFileOperationProgressSink)]
struct RecycleSink {
    entry: Item,
    before: Identity,
    success: Arc<AtomicBool>,
}
fn approve(flags: u32, unchanged: bool) -> bool {
    flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 != 0 && unchanged
}
#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for RecycleSink_Impl {
    fn StartOperations(&self) -> Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> Result<()> {
        Ok(())
    }
    fn PreDeleteItem(&self, flags: u32, _: Ref<IShellItem>) -> Result<()> {
        if approve(
            flags,
            identity(&self.entry).is_ok_and(|id| id == self.before),
        ) {
            Ok(())
        } else {
            Err(Error::from_hresult(E_ABORT))
        }
    }
    fn PostDeleteItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        hr: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        self.success.store(completed(hr), Ordering::Release);
        Ok(())
    }
    fn PreMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Err(Error::from_hresult(E_ABORT))
    }
    fn PostMoveItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
    ) -> Result<()> {
        Err(Error::from_hresult(E_ABORT))
    }
    fn PostCopyItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(Error::from_hresult(E_ABORT))
    }
    fn PostRenameItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<IShellItem>, _: &PCWSTR) -> Result<()> {
        Err(Error::from_hresult(E_ABORT))
    }
    fn PostNewItem(
        &self,
        _: u32,
        _: Ref<IShellItem>,
        _: &PCWSTR,
        _: &PCWSTR,
        _: u32,
        _: HRESULT,
        _: Ref<IShellItem>,
    ) -> Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> Result<()> {
        Ok(())
    }
}
pub fn recycle(items: &[Item]) -> DResult<()> {
    if items.is_empty() {
        return Ok(());
    }
    let ids = items.iter().map(identity).collect::<DResult<Vec<_>>>()?;
    if items.iter().map(identity).collect::<DResult<Vec<_>>>()? != ids {
        return Err("文件已变化，本次回收已取消。".into());
    }
    unsafe {
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_ALL)?;
        op.SetOperationFlags(
            FOFX_RECYCLEONDELETE
                | FOFX_ADDUNDORECORD
                | FOFX_EARLYFAILURE
                | FOF_NO_CONNECTED_ELEMENTS
                | FOF_ALLOWUNDO
                | FOF_SILENT
                | FOF_NOCONFIRMATION
                | FOF_NOERRORUI
                | FOF_NOCONFIRMMKDIR,
        )?;
        let mut results = vec![];
        for (e, before) in items.iter().zip(ids) {
            let path = wide(&e.path);
            let si: IShellItem = SHCreateItemFromParsingName(PCWSTR(path.as_ptr()), None)?;
            let success = Arc::new(AtomicBool::new(false));
            results.push(success.clone());
            let guard: IFileOperationProgressSink = RecycleSink {
                entry: e.clone(),
                before,
                success,
            }
            .into();
            op.DeleteItem(&si, &guard)?;
        }
        let result = op.PerformOperations();
        if result.is_err()
            || op.GetAnyOperationsAborted()?.as_bool()
            || !results.iter().all(|v| v.load(Ordering::Acquire))
            || items
                .iter()
                .any(|e| Path::new(&e.path).try_exists().unwrap_or(true))
        {
            return Err(
                "Windows 未确认全部项目已回收。请核对原目录及回收站，程序不会改为永久删除。".into(),
            );
        }
    }
    Ok(())
}
#[cfg(test)]
thread_local! {static QA_ROOT: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "uses the Windows recycle bin for unique, freshly created test objects only"]
    fn shell_recycle_fixture() {
        use std::fs;
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        let uid = unsafe { CoCreateGuid().unwrap() };
        let root = std::env::temp_dir().join(format!("GridDesk-qa-{uid:?}"));
        fs::create_dir(&root).unwrap();
        QA_ROOT.with(|v| *v.borrow_mut() = Some(root.clone()));
        let make = |kind, ext: &str| {
            let title = format!("GridDesk-测试-{uid:?}.{ext}");
            let path = root.join(&title);
            if kind == Kind::Folder {
                fs::create_dir(&path).unwrap();
                fs::write(path.join("test.txt"), b"QA").unwrap();
            } else {
                fs::write(&path, b"QA").unwrap();
            }
            Item {
                id: title.clone(),
                title,
                path: path.to_str().unwrap().to_string(),
                sub: String::new(),
                kind: Some(kind),
                source: Some(Source::Downloads),
            }
        };
        let items = [make(Kind::Video, "mp4"), make(Kind::Folder, "qa")];
        let res = recycle(&items);
        eprintln!(
            "existing {:?} QA={uid:?}",
            items.each_ref().map(|e| Path::new(&e.path).exists())
        );
        res.unwrap();
        assert!(items.iter().all(|e| !Path::new(&e.path).exists()));
        QA_ROOT.with(|v| *v.borrow_mut() = None);
        unsafe {
            CoUninitialize();
        }
    }
    #[test]
    fn only_completed_recycle_results_are_accepted() {
        assert!(completed(S_OK));
        assert!(completed(COPYENGINE_S_DONT_PROCESS_CHILDREN));
        for hr in [
            COPYENGINE_S_USER_IGNORED,
            COPYENGINE_S_PENDING,
            E_ABORT,
            S_FALSE,
        ] {
            assert!(!completed(hr));
        }
    }
    #[test]
    fn never_fall_back_to_permanent_delete() {
        assert!(!approve(0, true));
        assert!(!approve(128, false));
        assert!(approve(128, true));
        assert!(recycle(&[]).is_ok());
    }
}
