//! An icon-visibility lease is journaled before Explorer is changed.
//! A second local process acknowledges readiness and owns crash recovery.
use super::{DResult, local, read_json, wide, write_json};
use serde::{Deserialize, Serialize};
use std::{
    os::windows::process::CommandExt,
    process::{self, Child, Command},
    thread,
    time::Duration,
};
use windows::{
    Win32::{
        Foundation::*,
        System::{
            Com::*, Diagnostics::ToolHelp::*, RemoteDesktop::ProcessIdToSessionId, Threading::*,
            Variant::VARIANT,
        },
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{Interface, PCWSTR},
};

pub const HUB: PCWSTR = windows::core::w!("GridDesk.Rust.Desktop.2.Control");
pub const MSG_PAUSE: u32 = WM_APP + 92;
pub fn paused() -> bool {
    current().is_some_and(|h| unsafe {
        windows::Win32::UI::WindowsAndMessaging::GetPropW(h, windows::core::w!("GridDesk.Paused")).0
            as usize
            == 1
    })
}
pub const MSG_RESTORE: u32 = WM_APP + 14;
pub const MSG_REFRESH: u32 = WM_APP + 15;
pub const MSG_SETTINGS: u32 = WM_APP + 16;
const JOURNAL: &str = "session-2.json";

struct Handle(HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn session(pid: u32) -> Option<u32> {
    let mut n = 0;
    unsafe {
        ProcessIdToSessionId(pid, &mut n).ok()?;
    }
    Some(n)
}
pub fn processes() -> DResult<Vec<(u32, String)>> {
    let id = session(process::id()).ok_or("无法确认当前会话")?;
    unsafe {
        let list = Handle(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)?);
        let mut row = PROCESSENTRY32W {
            dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        Process32FirstW(list.0, &mut row)?;
        let mut out = vec![];
        loop {
            let n = row
                .szExeFile
                .iter()
                .position(|c| *c == 0)
                .unwrap_or(row.szExeFile.len());
            let name = String::from_utf16_lossy(&row.szExeFile[..n]).to_ascii_lowercase();
            if matches!(
                name.as_str(),
                "desktopcards.exe"
                    | "pecofence.exe"
                    | "lumadock.exe"
                    | "fences.exe"
                    | "ticktick.exe"
                    | "cockpit-tools.exe"
                    | "explorer.exe"
            ) && session(row.th32ProcessID) == Some(id)
            {
                out.push((row.th32ProcessID, name))
            }
            if Process32NextW(list.0, &mut row).is_err() {
                break;
            }
        }
        Ok(out)
    }
}
pub fn conflict() -> DResult<()> {
    for (_, name) in processes()? {
        if matches!(
            name.as_str(),
            "desktopcards.exe" | "pecofence.exe" | "lumadock.exe" | "fences.exe"
        ) {
            return Err(
                format!("请先从托盘正常退出正在管理桌面的 {name}，再应用 GridDesk。").into(),
            );
        }
    }
    Ok(())
}
pub fn current() -> Option<HWND> {
    unsafe { FindWindowW(HUB, PCWSTR::null()).ok() }
}
pub fn tell(msg: u32) -> bool {
    current().is_some_and(|h| unsafe { PostMessageW(Some(h), msg, WPARAM(0), LPARAM(0)).is_ok() })
}
pub fn child(args: &[&str]) -> DResult<Child> {
    Ok(Command::new(std::env::current_exe()?)
        .args(args)
        .creation_flags(0x08000000)
        .spawn()?)
}
fn desktop_view() -> DResult<IFolderView2> {
    unsafe {
        let list: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let empty = VARIANT::from(0_i32);
        let mut h = 0;
        let dispatch = list.FindWindowSW(&empty, &empty, SWC_DESKTOP, &mut h, SWFO_NEEDDISPATCH)?;
        if h == 0 {
            return Err("Windows 桌面尚未就绪".into());
        }
        let provider: IServiceProvider = dispatch.cast()?;
        let browser: IShellBrowser = provider.QueryService(&SID_STopLevelBrowser)?;
        Ok(browser.QueryActiveShellView()?.cast()?)
    }
}
pub fn hidden() -> DResult<bool> {
    let view = desktop_view()?;
    Ok(unsafe { view.GetCurrentFolderFlags()? } & FWF_NOICONS.0 as u32 != 0)
}
fn set_hidden(want: bool) -> DResult<()> {
    let view = desktop_view()?;
    let flag = FWF_NOICONS.0 as u32;
    unsafe {
        if (view.GetCurrentFolderFlags()? & flag != 0) != want {
            view.SetCurrentFolderFlags(flag, if want { flag } else { 0 })?;
        }
        if (view.GetCurrentFolderFlags()? & flag != 0) != want {
            return Err("Windows 桌面图标状态未按预期切换".into());
        }
    }
    Ok(())
}
#[derive(Serialize, Deserialize)]
struct Ticket {
    pid: u32,
    key: String,
    was_hidden: bool,
    active: bool,
}
fn ticket() -> DResult<Option<Ticket>> {
    let p = local()?.join(JOURNAL);
    if !p.exists() {
        return Ok(None);
    }
    Ok(Some(read_json(&p)?))
}
fn restore_if(key: &str) -> DResult<()> {
    let Some(mut t) = ticket()?.filter(|t| t.active && t.key == key) else {
        return Ok(());
    };
    set_hidden(t.was_hidden)?;
    t.active = false;
    write_json(&local()?.join(JOURNAL), &t)
}
pub fn restore_request() -> DResult<()> {
    if tell(MSG_RESTORE) {
        return Ok(());
    }
    if let Some(t) = ticket()?.filter(|t| t.active) {
        conflict()?;
        restore_if(&t.key)?;
    }
    Ok(())
}
pub fn guard(key: &str) -> DResult<()> {
    let t = ticket()?
        .filter(|t| t.active && t.key == key)
        .ok_or("没有匹配的恢复任务")?;
    if session(t.pid) != session(process::id()) {
        return Err("会话已变化".into());
    }
    unsafe {
        let pid = Handle(OpenProcess(PROCESS_SYNCHRONIZE, false, t.pid)?);
        let name = wide(&t.key);
        let ready = Handle(OpenEventW(
            EVENT_MODIFY_STATE,
            false,
            PCWSTR(name.as_ptr()),
        )?);
        SetEvent(ready.0)?;
        if WaitForSingleObject(pid.0, INFINITE) != WAIT_OBJECT_0 {
            return Err("无法确认主程序退出".into());
        }
    }
    for _ in 0..30 {
        if restore_if(key).is_ok() {
            return Ok(());
        }
        thread::sleep(Duration::from_millis(500));
    }
    Err("请使用开始菜单中的 GridDesk 还原入口".into())
}
pub struct Instance {
    _handle: Handle,
}
impl Instance {
    pub fn create() -> DResult<Self> {
        let handle =
            unsafe { CreateMutexW(None, false, windows::core::w!("Local\\GridDesk2.Host"))? };
        let status = unsafe { GetLastError() };
        let _handle = Handle(handle);
        if status == ERROR_ALREADY_EXISTS {
            return Err("桌面卡片已经在运行".into());
        }
        Ok(Self { _handle })
    }
}
pub struct Lease {
    key: String,
    guard: Child,
    released: bool,
}
impl Lease {
    pub fn open() -> DResult<Self> {
        conflict()?;
        if let Some(t) = ticket()?.filter(|t| t.active) {
            restore_if(&t.key)?
        }
        let key = format!("Local\\GridDesk2-{:?}", unsafe { CoCreateGuid()? });
        let before = hidden()?;
        let e = wide(&key);
        let signal = Handle(unsafe { CreateEventW(None, true, false, PCWSTR(e.as_ptr()))? });
        let t = Ticket {
            pid: process::id(),
            key: key.clone(),
            was_hidden: before,
            active: true,
        };
        write_json(&local()?.join(JOURNAL), &t)?;
        let child = match child(&["--restore-guard", &key]) {
            Ok(p) => p,
            Err(err) => {
                restore_if(&key)?;
                return Err(err);
            }
        };
        let mut me = Self {
            key,
            guard: child,
            released: false,
        };
        if unsafe { WaitForSingleObject(signal.0, 7000) } != WAIT_OBJECT_0 || !me.alive() {
            return Err("恢复助手未就绪，保留原桌面".into());
        }
        set_hidden(true)?;
        Ok(me)
    }
    pub fn alive(&mut self) -> bool {
        matches!(self.guard.try_wait(), Ok(None))
    }
    pub fn restore(&mut self) -> DResult<()> {
        if !self.released {
            restore_if(&self.key)?;
            self.released = true;
        }
        Ok(())
    }
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.restore();
    }
}

pub fn end_session() -> DResult<()> {
    if let Some(t) = ticket()?.filter(|v| v.active && v.pid == process::id()) {
        restore_if(&t.key)?;
    }
    Ok(())
}
pub fn set_live_status(count: usize, scene: usize, stacked: bool, live: bool) -> DResult<()> {
    write_json(
        &local()?.join("host-status.json"),
        &serde_json::json!({"pid":process::id(),"cards":count,"scene":scene,"stacked":stacked,"live":live}),
    )
}

/// Explicit local acceptance test only. Leave the lease to the helper so the
/// same code path as an unexpected host exit is exercised without killing a process.
pub fn test_guard() -> DResult<()> {
    if current().is_some() {
        return Err("请在实际桌面未启用时测试".into());
    }
    let _owner = Instance::create()?;
    let watch = Lease::open()?;
    let live = hidden()?;
    if !live {
        return Err("桌面接口未切换".into());
    }
    std::mem::forget(watch);
    println!("Guard acknowledged, returning control to recovery process");
    Ok(())
}
