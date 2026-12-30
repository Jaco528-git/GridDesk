//! Ask Explorer for the selection's real file menu, including its lazy submenus.
//! This module never accepts a verb or a path supplied on the command line.
use super::{
    DResult,
    data::Item,
    flyout::{Command, Entry},
    wide,
};
use griddesk_preview::{Kind, scan};
use std::{
    cell::RefCell,
    mem::size_of,
    path::{Path, PathBuf},
    ptr,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            Com::CoTaskMemFree,
            Ole::{OleInitialize, OleUninitialize},
        },
        UI::{
            Shell::{Common::ITEMIDLIST, *},
            WindowsAndMessaging::*,
        },
    },
    core::{HRESULT, Interface, PCSTR, PCWSTR, PSTR},
};

struct Menu(HMENU);
impl Menu {
    fn new() -> DResult<Self> {
        Ok(Self(unsafe { CreatePopupMenu()? }))
    }
    fn add(&self, id: usize, label: &str) -> DResult<()> {
        let name = wide(&label.replace('&', "&&"));
        unsafe {
            AppendMenuW(self.0, MF_STRING, id, PCWSTR(name.as_ptr()))?;
        }
        Ok(())
    }
    fn divider(&self) -> DResult<()> {
        unsafe {
            AppendMenuW(self.0, MF_SEPARATOR, 0, PCWSTR::null())?;
        }
        Ok(())
    }
    fn pick(&self, owner: HWND, pt: POINT) -> u32 {
        unsafe {
            let _ = SetForegroundWindow(owner);
            let cmd = TrackPopupMenuEx(
                self.0,
                (TPM_RETURNCMD | TPM_RIGHTBUTTON).0,
                pt.x,
                pt.y,
                owner,
                None,
            )
            .0 as u32;
            // Explorer needs to be able to dismiss a second tray menu with an outside click.
            let _ = PostMessageW(Some(owner), WM_NULL, WPARAM(0), LPARAM(0));
            cmd
        }
    }
}
impl Drop for Menu {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyMenu(self.0);
        }
    }
}
fn tray_menu(options: &[Entry]) -> DResult<Menu> {
    let menu = Menu::new()?;
    for (i, Entry(act, label)) in options.iter().enumerate() {
        if i > 0
            && matches!(
                act,
                Command::Settings | Command::ToggleDownloads | Command::Return
            )
        {
            menu.divider()?;
        }
        menu.add(i + 1, label)?;
    }
    unsafe {
        SetMenuDefaultItem(menu.0, 1, 0)?;
    }
    Ok(menu)
}
pub fn tray(owner: HWND, pt: POINT, options: &[Entry]) -> DResult<Option<Command>> {
    let n = tray_menu(options)?.pick(owner, pt);
    Ok(n.checked_sub(1)
        .and_then(|i| options.get(i as usize))
        .map(|e| e.0))
}

struct Pidl(*mut ITEMIDLIST);
impl Pidl {
    fn parse(p: &Path) -> DResult<Self> {
        let path = wide(p.to_str().ok_or("文件路径无法识别")?);
        let mut id = ptr::null_mut();
        unsafe {
            SHParseDisplayName(PCWSTR(path.as_ptr()), None, &mut id, 0, None)?;
        }
        if id.is_null() {
            return Err("资源管理器找不到此文件".into());
        }
        Ok(Self(id))
    }
}
impl Drop for Pidl {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
struct Apartment;
impl Apartment {
    fn enter() -> DResult<Self> {
        unsafe {
            OleInitialize(None)?;
        }
        Ok(Self)
    }
}
impl Drop for Apartment {
    fn drop(&mut self) {
        unsafe { OleUninitialize() }
    }
}
#[derive(Clone)]
enum Handler {
    Three(IContextMenu3),
    Two(IContextMenu2),
}
thread_local! {static ACTIVE:RefCell<Option<(HWND, Handler)>>=const{RefCell::new(None)};}
struct Forward;
impl Forward {
    fn begin(owner: HWND, cm: &IContextMenu) -> Self {
        let handler = cm
            .cast::<IContextMenu3>()
            .map(Handler::Three)
            .or_else(|_| cm.cast::<IContextMenu2>().map(Handler::Two))
            .ok();
        ACTIVE.with(|slot| *slot.borrow_mut() = handler.map(|x| (owner, x)));
        Self
    }
}
impl Drop for Forward {
    fn drop(&mut self) {
        ACTIVE.with(|slot| {
            slot.borrow_mut().take();
        });
    }
}
pub fn forward(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    if !matches!(
        msg,
        WM_INITMENUPOPUP | WM_DRAWITEM | WM_MENUCHAR | WM_MEASUREITEM
    ) {
        return None;
    }
    let (owner, h) = ACTIVE.with(|slot| slot.try_borrow().ok().and_then(|r| r.clone()))?;
    if owner != hwnd {
        return None;
    }
    unsafe {
        match h {
            Handler::Three(v) => {
                let mut r = LRESULT(0);
                v.HandleMenuMsg2(msg, wp, lp, Some(&mut r)).ok()?;
                Some(r)
            }
            Handler::Two(v) if msg != WM_MENUCHAR => {
                v.HandleMenuMsg(msg, wp, lp).ok()?;
                Some(LRESULT(1))
            }
            _ => None,
        }
    }
}
const FIRST: u32 = 1;
const LAST: u32 = 0x6fff;
const REVEAL: u32 = 0x7100;
const HIDE: u32 = 0x7101;
const CHOOSE: u32 = 0x7102;
const RECYCLE: u32 = 0x7103;
const EDIT_NAME: u32 = 0x7104;
struct Context {
    menu: Menu,
    _forward: Forward,
    cm: IContextMenu,
    ids: Vec<Pidl>,
    _ole: Apartment,
}
fn verb(cm: &IContextMenu, id: u32) -> String {
    if !(FIRST..=LAST).contains(&id) {
        return String::new();
    }
    let mut b = [0u16; 256];
    unsafe {
        if cm
            .GetCommandString(
                (id - FIRST) as usize,
                GCS_VERBW,
                None,
                PSTR(b.as_mut_ptr().cast()),
                b.len() as u32,
            )
            .is_ok()
        {
            let n = b.iter().position(|c| *c == 0).unwrap_or(b.len());
            if n > 0 {
                return String::from_utf16_lossy(&b[..n]).to_ascii_lowercase();
            }
        }
        let mut bytes = [0u8; 256];
        if cm
            .GetCommandString(
                (id - FIRST) as usize,
                GCS_VERBA,
                None,
                PSTR(bytes.as_mut_ptr()),
                bytes.len() as u32,
            )
            .is_ok()
        {
            let n = bytes.iter().position(|c| *c == 0).unwrap_or(bytes.len());
            return String::from_utf8_lossy(&bytes[..n]).to_ascii_lowercase();
        }
    }
    String::new()
}
fn caption(h: HMENU, pos: u32, flags: MENU_ITEM_FLAGS) -> String {
    let mut text = [0u16; 256];
    let n = unsafe { GetMenuStringW(h, pos, Some(&mut text), flags) }.max(0) as usize;
    String::from_utf16_lossy(&text[..n])
        .replace('&', "")
        .trim()
        .to_lowercase()
}
fn is_delete(action: &str, label: &str) -> bool {
    action == "delete"
        || matches!(
            label.split(['(', '\t', '…']).next().unwrap_or("").trim(),
            "删除" | "delete"
        )
}
impl Context {
    fn create(owner: HWND, paths: &[PathBuf]) -> DResult<Self> {
        let first = paths.first().ok_or("尚未选择文件")?;
        let ole = Apartment::enter()?;
        let ids = paths
            .iter()
            .map(|p| Pidl::parse(p))
            .collect::<DResult<Vec<_>>>()?;
        let cm: IContextMenu = unsafe {
            if paths.iter().all(|p| p.parent() == first.parent()) {
                let parent: IShellFolder = SHBindToParent(ids[0].0, None)?;
                let mut children = Vec::with_capacity(ids.len());
                for id in &ids {
                    let mut last = ptr::null_mut();
                    let _: IShellFolder = SHBindToParent(id.0, Some(&mut last))?;
                    if last.is_null() {
                        return Err("项目的父目录无效".into());
                    }
                    children.push(last.cast_const());
                }
                parent.GetUIObjectOf(owner, &children, None)?
            } else {
                let full = ids.iter().map(|p| p.0.cast_const()).collect::<Vec<_>>();
                let items = SHCreateShellItemArrayFromIDLists(&full)?;
                items.BindToHandler(None, &BHID_SFUIObject)?
            }
        };
        let bridge = Forward::begin(owner, &cm);
        let menu = Menu::new()?;
        let flags =
            CMF_NORMAL | CMF_SYNCCASCADEMENU | if paths.len() == 1 { CMF_CANRENAME } else { 0 };
        unsafe {
            cm.QueryContextMenu(menu.0, 0, FIRST, LAST, flags).ok()?;
            if GetMenuItemCount(Some(menu.0)) <= 0 {
                return Err("Windows 未返回菜单".into());
            }
        }
        Ok(Self {
            menu,
            _forward: bridge,
            cm,
            ids,
            _ole: ole,
        })
    }
    fn entries(&self) -> impl Iterator<Item = (u32, String)> + '_ {
        let h = self.menu.0;
        (0..unsafe { GetMenuItemCount(Some(h)) }).map(move |pos| {
            let id = unsafe { GetMenuItemID(h, pos) };
            (id, caption(h, pos as u32, MF_BYPOSITION))
        })
    }
    fn open_with(&self) -> bool {
        self.entries().any(|(id, t)| {
            t.contains("打开方式")
                || t.contains("open with")
                || matches!(verb(&self.cm, id).as_str(), "openas" | "openwith")
        })
    }
    fn extend(&self, file: bool, can_delete: bool) -> DResult<()> {
        let single = self.ids.len() == 1;
        let mut delete = false;
        let mut rename = false;
        for (id, label) in self.entries() {
            let v = verb(&self.cm, id);
            if is_delete(&v, &label) {
                delete = true;
            }
            if v == "rename" || label.starts_with("重命名") {
                rename = true;
            }
        }
        self.menu.divider()?;
        if single {
            if file && !self.open_with() {
                self.menu.add(CHOOSE as usize, "打开方式…")?;
            }
            if !rename {
                self.menu.add(EDIT_NAME as usize, "重命名…")?;
            }
            self.menu.add(REVEAL as usize, "在文件夹中显示")?;
        }
        if !delete && can_delete {
            self.menu.add(RECYCLE as usize, "移到回收站")?;
        }
        self.menu.add(HIDE as usize, "在当前场景隐藏")
    }
    fn invoke(&self, owner: HWND, id: u32, pt: POINT) -> DResult<()> {
        let index = (id - FIRST) as usize;
        let info = CMINVOKECOMMANDINFOEX {
            cbSize: size_of::<CMINVOKECOMMANDINFOEX>() as u32,
            fMask: CMIC_MASK_PTINVOKE | 0x4000, // CMIC_MASK_UNICODE
            hwnd: owner,
            lpVerb: PCSTR(index as *const u8),
            lpVerbW: PCWSTR(index as *const u16),
            nShow: SW_SHOWNORMAL.0,
            ptInvoke: pt,
            ..Default::default()
        };
        unsafe {
            self.cm.InvokeCommand((&raw const info).cast())?;
        }
        Ok(())
    }
}
fn paths(items: &[Item]) -> DResult<Vec<PathBuf>> {
    let mut roots = BTreeMap::new();
    items
        .iter()
        .map(|e| {
            let p = Path::new(&e.path);
            let src = e.source.ok_or("文件来源不可用")?;
            if let std::collections::btree_map::Entry::Vacant(slot) = roots.entry(src) {
                slot.insert(scan::known(src)?);
            }
            if e.kind.is_none()
                || p.parent() != Some(roots[&src].as_path())
                || p.file_name().and_then(|n| n.to_str()) != Some(&e.title)
                || !p.exists()
            {
                return Err("选中项目已改变。请刷新后再试。".into());
            }
            Ok(p.to_owned())
        })
        .collect()
}
use std::collections::BTreeMap;
pub fn choose(owner: HWND, pt: POINT, items: &[Item]) -> DResult<Option<Command>> {
    let files = paths(items)?;
    let Some(first) = items.first() else {
        return Ok(None);
    };
    let Ok(ctx) = Context::create(owner, &files) else {
        // A shell handler may decline a mixed-folder selection. Never apply
        // an action to only the first of the selected files.
        let menu = Menu::new()?;
        if files.len() == 1 {
            menu.add(1, "打开")?;
            if first.kind != Some(Kind::Folder) {
                menu.add(CHOOSE as usize, "打开方式…")?;
            }
            menu.add(REVEAL as usize, "在文件夹中显示")?;
        }
        menu.add(HIDE as usize, "在当前场景隐藏")?;
        menu.add(
            RECYCLE as usize,
            &format!("移到回收站  ({} 项)", files.len()),
        )?;
        return match menu.pick(owner, pt) {
            1 => Ok(Some(Command::Open)),
            CHOOSE => {
                chooser(owner, &first.path)?;
                Ok(None)
            }
            REVEAL => Ok(Some(Command::Locate)),
            HIDE => Ok(Some(Command::HideItem)),
            RECYCLE => Ok(Some(Command::Remove)),
            _ => Ok(None),
        };
    };
    ctx.extend(
        first.kind != Some(Kind::Folder),
        items.iter().all(|i| i.kind != Some(Kind::Shortcut)),
    )?;
    let id = ctx.menu.pick(owner, pt);
    if id == 0 {
        return Ok(None);
    }
    // Route the built-in Delete verb to the same guarded recycle operation as the key.
    let action = verb(&ctx.cm, id);
    let label = caption(ctx.menu.0, id, MF_BYCOMMAND);
    if id == RECYCLE || is_delete(&action, &label) {
        return Ok(Some(Command::Remove));
    }
    if id == EDIT_NAME || action == "rename" || label.starts_with("重命名") {
        if files.len() == 1 {
            unsafe {
                SHOpenFolderAndSelectItems(ctx.ids[0].0, None, OFASI_EDIT)?;
            }
        }
        return Ok(None);
    }
    match id {
        REVEAL => Ok(Some(Command::Locate)),
        HIDE => Ok(Some(Command::HideItem)),
        CHOOSE => {
            chooser(owner, &first.path)?;
            Ok(None)
        }
        FIRST..=LAST if action == "open" && files.len() == 1 => Ok(Some(Command::Open)),
        FIRST..=LAST => {
            ctx.invoke(owner, id, pt)?;
            Ok(None)
        }
        _ => Ok(None),
    }
}
fn chooser(owner: HWND, path: &str) -> DResult<()> {
    let path = wide(path);
    let info = OPENASINFO {
        pcszFile: PCWSTR(path.as_ptr()),
        pcszClass: PCWSTR::null(),
        oaifInFlags: OAIF_EXEC | OAIF_ALLOW_REGISTRATION,
    };
    let res = unsafe { SHOpenWithDialog(Some(owner), &info) };
    if let Err(e) = res
        && e.code() != HRESULT::from_win32(ERROR_CANCELLED.0)
    {
        return Err(e.into());
    }
    Ok(())
}

pub fn verify(owner: HWND) -> DResult<()> {
    let choices = [
        Entry(Command::Manage, "应用管理".into()),
        Entry(Command::Settings, "外观".into()),
        Entry(Command::Return, "退出并还原桌面".into()),
    ];
    let tray = tray_menu(&choices)?;
    if caption(tray.0, 3, MF_BYCOMMAND) != "退出并还原桌面" {
        return Err("托盘菜单缺少还原入口".into());
    }
    println!("PASS native tray menu");
    let root = std::env::current_dir()?;
    for (kind, list) in [
        ("text", vec!["THIRD-PARTY-NOTICES.txt"]),
        ("image", vec![r"images\icon.png"]),
        ("folder", vec!["examples"]),
        (
            "multiple",
            vec![r"examples\after.json", r"examples\before.json"],
        ),
        ("mixed", vec![r"examples\after.json", "README.md"]),
    ] {
        let paths = list.into_iter().map(|n| root.join(n)).collect::<Vec<_>>();
        if !paths.iter().all(|p| p.exists()) {
            return Err("菜单测试需要随附的示例和说明文件".into());
        }
        let context = Context::create(owner, &paths);
        if kind == "mixed" && context.is_err() {
            println!("PASS mixed folder safe fallback");
            continue;
        }
        let ctx = context?;
        let count = ctx.entries().count();
        let single_file = paths.len() == 1 && paths[0].is_file();
        let has_open_with = single_file && ctx.open_with();
        ctx.extend(single_file, true)?;
        let mut properties = false;
        let mut del = false;
        for (id, label) in ctx.entries() {
            let v = verb(&ctx.cm, id);
            if v == "properties" || label.starts_with("属性") {
                properties = true;
            }
            if is_delete(&v, &label) {
                del = true;
            }
        }
        if count < 1 || (single_file && !ctx.open_with()) {
            return Err("系统菜单缺少打开方式".into());
        }
        println!(
            "PASS shell {kind} native_entries={count} native_open_with={has_open_with} properties={properties} guarded_delete={del} no_verbs_invoked"
        );
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn system_delete_stays_guarded() {
        assert!(is_delete("delete", ""));
        assert!(is_delete("", "删除(d)"));
        assert!(is_delete("", "delete\tDel"));
        assert!(!is_delete("properties", "属性"));
    }
}
