use super::{DResult, session};
use crate::layout::{Rect, r};
use std::{collections::HashSet, mem::size_of};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Dwm::*, Gdi::*},
        UI::{HiDpi::*, WindowsAndMessaging::*},
    },
    core::{BOOL, PCWSTR, w},
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Monitor {
    pub x: i32,
    pub y: i32,
    pub w: f32,
    pub h: f32,
    pub scale: f32,
    pub primary: bool,
}
impl Monitor {
    pub fn xy(self, x: f32, y: f32) -> (i32, i32) {
        (
            self.x + (x * self.scale).round() as i32,
            self.y + (y * self.scale).round() as i32,
        )
    }
    pub fn dip(self, x: i32, y: i32) -> (f32, f32) {
        (
            (x - self.x) as f32 / self.scale,
            (y - self.y) as f32 / self.scale,
        )
    }
    pub fn bounds(self) -> Rect {
        r(0., 0., self.w, self.h)
    }
    pub fn native(self, b: Rect) -> RECT {
        let (left, top) = self.xy(b.x, b.y);
        RECT {
            left,
            top,
            right: left + (b.w * self.scale).round() as i32,
            bottom: top + (b.h * self.scale).round() as i32,
        }
    }
}
unsafe extern "system" fn visit(m: HMONITOR, _: HDC, _: *mut RECT, l: LPARAM) -> BOOL {
    unsafe {
        let list = &mut *(l.0 as *mut Vec<Monitor>);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(m, &mut info).as_bool() {
            let mut x = 0;
            let mut y = 0;
            if GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut x, &mut y).is_err() {
                x = GetDpiForSystem();
            }
            let scale = x.max(96) as f32 / 96.;
            let b = info.rcWork;
            list.push(Monitor {
                x: b.left,
                y: b.top,
                w: (b.right - b.left) as f32 / scale,
                h: (b.bottom - b.top) as f32 / scale,
                scale,
                primary: info.dwFlags & 1 != 0,
            });
        }
        BOOL(1)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct Screens {
    pub list: Vec<Monitor>,
    pub reserved: Vec<(usize, Rect)>,
}
pub fn read() -> DResult<Screens> {
    let mut list: Vec<Monitor> = vec![];
    unsafe {
        EnumDisplayMonitors(
            None,
            None,
            Some(visit),
            LPARAM((&mut list as *mut Vec<Monitor>) as isize),
        )
        .ok()?;
    }
    list.sort_by_key(|m| (!m.primary, m.x));
    if list.is_empty() {
        return Err("没有可用的桌面工作区".into());
    }
    let mut result = Screens {
        list,
        reserved: vec![],
    };
    result.widgets()?;
    Ok(result)
}
pub fn class(h: HWND) -> String {
    let mut buf = [0u16; 200];
    let n = unsafe { GetClassNameW(h, &mut buf) }.max(0) as usize;
    String::from_utf16_lossy(&buf[..n])
}
thread_local! {
 static FOUND:std::cell::RefCell<Vec<(HWND,bool,usize,Rect)>>=const{std::cell::RefCell::new(Vec::new())};
}
struct Search<'a> {
    apps: Vec<(u32, String)>,
    screens: &'a mut Screens,
}
unsafe extern "system" fn widget(h: HWND, l: LPARAM) -> BOOL {
    unsafe {
        let data = &mut *(l.0 as *mut Search<'_>);
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if data.apps.iter().any(|(n, _)| *n == pid)
            && IsWindowVisible(h).as_bool()
            && !IsIconic(h).as_bool()
        {
            let mut cloak = 0i32;
            let mut b = RECT::default();
            let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, (&mut cloak as *mut i32).cast(), 4);
            if cloak == 0 && GetWindowRect(h, &mut b).is_ok() {
                let name = class(h);
                let ex = GetWindowLongW(h, GWL_EXSTYLE) as u32;
                let style = GetWindowLongW(h, GWL_STYLE) as u32;
                let tick = name.starts_with("HwndWrapper[TickTick.exe;")
                    && ex & WS_EX_TOOLWINDOW.0 != 0
                    && style & WS_CAPTION.0 == 0;
                let meter = name == "Tauri Window" && style & WS_THICKFRAME.0 == 0;
                for (i, m) in data.screens.list.iter().copied().enumerate() {
                    let (x, y) = m.dip(b.left, b.top);
                    let w = (b.right - b.left) as f32 / m.scale;
                    let ht = (b.bottom - b.top) as f32 / m.scale;
                    let known = (tick && ht >= 220. && w >= 120.)
                        || (meter
                            && (120.0..=435.).contains(&w)
                            && (160.0..=710.).contains(&ht)
                            && ht >= w * 0.65);
                    if known && x < m.w && y < m.h && x + w > 0. && y + ht > 0. {
                        let raw = r(x, y, w, ht);
                        if m.bounds().has((raw.cx(), raw.cy())) {
                            FOUND.with(|v| {
                                let mut list = v.borrow_mut();
                                if !list.iter().any(|(id, _, _, _)| *id == h) {
                                    list.push((h, tick, i, raw));
                                }
                            });
                        }
                        let a = (i, reserved_slot(m, raw, tick));
                        if !data.screens.reserved.contains(&a) {
                            data.screens.reserved.push(a);
                        }
                    }
                }
            }
        }
        BOOL(1)
    }
}
impl Screens {
    /// Independent memory for each arrangement, including portrait vs landscape
    /// and per-monitor scale. Widget motion alone never creates a profile.
    pub fn signature(&self) -> String {
        self.list
            .iter()
            .map(|m| {
                format!(
                    "{},{}-{}x{}@{}",
                    m.x,
                    m.y,
                    m.w.round() as i32,
                    m.h.round() as i32,
                    (m.scale * 100.).round() as i32
                )
            })
            .collect::<Vec<_>>()
            .join("+")
    }
    pub fn key(&self, name: &str) -> String {
        format!("{}:{name}", self.signature())
    }
    fn widgets(&mut self) -> DResult<()> {
        self.reserved.clear();
        FOUND.with(|v| v.borrow_mut().clear());
        let apps = session::processes()?
            .into_iter()
            .filter(|(_, n)| matches!(n.as_str(), "ticktick.exe" | "cockpit-tools.exe"))
            .collect::<Vec<_>>();
        if apps.is_empty() {
            return Ok(());
        }
        let mut search = Search {
            apps,
            screens: self,
        };
        let ptr = LPARAM((&mut search as *mut Search<'_>) as isize);
        unsafe {
            EnumWindows(Some(widget), ptr)?;
            if let Some(shell) = desktop() {
                let _ = EnumChildWindows(Some(shell), Some(widget), ptr);
            }
        }
        self.reserved.sort_by(|a, b| {
            a.0.cmp(&b.0)
                .then(a.1.x.total_cmp(&b.1.x))
                .then(a.1.y.total_cmp(&b.1.y))
        });
        Ok(())
    }
    pub fn containing(&self, x: i32, y: i32) -> usize {
        self.list
            .iter()
            .position(|&m| m.bounds().has(m.dip(x, y)))
            .unwrap_or(0)
    }
}

pub fn desktop() -> Option<HWND> {
    unsafe {
        let shell = GetShellWindow();
        if shell.is_invalid() {
            return None;
        }
        let has_view =
            |h| FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), PCWSTR::null()).is_ok();
        if has_view(shell) {
            return Some(shell);
        }
        let mut prev = None;
        for _ in 0..64 {
            let h = FindWindowExW(None, prev, w!("WorkerW"), PCWSTR::null()).ok()?;
            if has_view(h) {
                return Some(h);
            }
            prev = Some(h)
        }
        None
    }
}
fn top(h: HWND) -> bool {
    unsafe { GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0 }
}
pub fn sync(windows: &[HWND]) -> bool {
    let Some(desk) = desktop() else { return false };
    unsafe {
        let fg = GetForegroundWindow();
        let raised = top(desk)
            && (windows.contains(&fg)
                || fg == desk
                || fg == GetShellWindow()
                || GetAncestor(fg, GA_ROOT) == desk);
        let mut already = HashSet::new();
        let mut cursor = desk;
        while let Ok(prev) = GetWindow(cursor, GW_HWNDPREV) {
            if !windows.contains(&prev) || !already.insert(prev.0 as usize) {
                break;
            }
            cursor = prev;
        }
        let set = |h, after| {
            SetWindowPos(
                h,
                Some(after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_NOSENDCHANGING,
            )
            .is_ok()
        };
        for &h in windows {
            let minimized = IsIconic(h).as_bool();
            if minimized {
                let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
            }
            if !minimized && top(h) == raised && already.contains(&(h.0 as usize)) {
                continue;
            }
            if top(h) && !raised {
                set(h, HWND_NOTOPMOST);
            }
            if top(desk) && !raised {
                set(h, HWND_BOTTOM);
                continue;
            }
            let prev = GetWindow(desk, GW_HWNDPREV).ok();
            if prev == Some(h) {
                continue;
            }
            let anchor = if raised {
                prev.filter(|v| top(*v)).unwrap_or(HWND_TOPMOST)
            } else {
                prev.filter(|v| !top(*v)).unwrap_or(HWND_TOP)
            };
            if !set(h, anchor) && !raised {
                // Some foreign HWNDs reject insertion (ERROR_ACCESS_DENIED).
                // Seed the desktop band with our own pane without touching that window.
                set(h, HWND_BOTTOM);
            }
        }
    }
    true
}
pub fn audit(windows: &[HWND]) -> bool {
    let Some(mut h) = desktop() else { return false };
    for _ in 0..windows.len() {
        let Ok(prev) = (unsafe { GetWindow(h, GW_HWNDPREV) }) else {
            return false;
        };
        if !windows.contains(&prev) {
            return false;
        }
        h = prev;
    }
    true
}

use windows::Win32::UI::Accessibility::*;
pub const STACK: u32 = WM_APP + 35;
unsafe extern "system" fn on_foreground(
    _: HWINEVENTHOOK,
    _: u32,
    _: HWND,
    _: i32,
    _: i32,
    _: u32,
    _: u32,
) {
    // No keys, text, or application titles. Notify the card thread about Z order only.
    session::tell(STACK);
}
pub struct Watch(HWINEVENTHOOK);
impl Watch {
    pub fn new() -> Self {
        Self(unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                None,
                Some(on_foreground),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        if !self.0.is_invalid() {
            unsafe {
                let _ = UnhookWinEvent(self.0);
            }
        }
    }
}

type Live = (Vec<HWND>, Vec<(usize, Rect)>, usize);
fn visible(map: &Screens) -> DResult<Live> {
    let mut panes = Vec::new();
    let mut rects = Vec::new();
    let mut topmost = 0;
    unsafe {
        let mut prev = None;
        while let Ok(h) = FindWindowExW(
            None,
            prev,
            w!("GridDesk.Rust.Desktop.2.Pane"),
            PCWSTR::null(),
        ) {
            prev = Some(h);
            if !IsWindowVisible(h).as_bool() {
                continue;
            }
            if top(h) {
                topmost += 1;
            }
            let mut rect = RECT::default();
            GetWindowRect(h, &mut rect)?;
            let index = map.containing(rect.left + 2, rect.top + 2);
            let screen = map.list[index];
            let (x, y) = screen.dip(rect.left, rect.top);
            let v = r(
                x,
                y,
                (rect.right - rect.left) as f32 / screen.scale,
                (rect.bottom - rect.top) as f32 / screen.scale,
            );
            rects.push((index, v));
            panes.push(h);
        }
    }
    Ok((panes, rects, topmost))
}
pub fn live_rects(map: &Screens) -> DResult<Vec<(usize, Rect)>> {
    Ok(visible(map)?.1)
}
pub fn inspect() -> DResult<()> {
    let map = read()?;
    let (panes, rects, topmost) = visible(&map)?;
    let mut conflicts = 0;
    let mut outside = 0;
    let grid_count = rects
        .iter()
        .filter(|(m, b)| super::grid::contains(map.list[*m], *b))
        .count();
    for (j, (m, card)) in rects.iter().enumerate() {
        if card.x < 0.
            || card.y < 0.
            || card.right() > map.list[*m].w
            || card.bottom() > map.list[*m].h
        {
            outside += 1
        }
        for (n, other) in rects.iter().skip(j + 1).chain(&map.reserved) {
            if m == n && super::layout::overlap(*card, *other) {
                conflicts += 1;
            }
        }
    }
    println!(
        "live={} visible={} primary={} monitors={} widgets={} overlaps={} outside={} at_shell={} topmost={} hidden={} on_grid={grid_count}",
        session::current().is_some(),
        panes.len(),
        rects.iter().filter(|a| a.0 == 0).count(),
        map.list.len(),
        map.reserved.len(),
        conflicts,
        outside,
        audit(&panes),
        topmost,
        session::hidden()?
    );
    if conflicts > 0 || outside > 0 {
        return Err("桌面布局未通过检查".into());
    }
    Ok(())
}

fn reserved_slot(m: Monitor, raw: Rect, tick: bool) -> Rect {
    use super::grid::{DX, DY, GAP};
    let w = raw.w.max(4. * DX - GAP).min(m.w);
    let h = raw.h.max(if tick { 12. } else { 6. } * DY - GAP).min(m.h);
    r(raw.x.clamp(0., m.w - w), raw.y.clamp(0., m.h - h), w, h)
}
fn magnet(value: f32, space: f32, pitch: f32) -> f32 {
    let start = super::grid::start(space, pitch);
    let nearest = start + ((value - start) / pitch).round() * pitch;
    if (nearest - value).abs() <= 8. {
        nearest
    } else {
        value
    }
}
#[derive(Default)]
pub struct DockMemory {
    profile: String,
    tracked: std::collections::BTreeMap<bool, (usize, usize, i32, i32)>,
}
impl DockMemory {
    pub fn update(&mut self, s: &Screens, v: &mut super::data::Choices) -> bool {
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
        if unsafe { GetAsyncKeyState(VK_LBUTTON.0 as i32) } < 0 {
            return false;
        }
        let sig = s.signature();
        let profile = format!("{}:{}:{sig}", v.key, v.display.dock);
        if profile != self.profile {
            self.tracked.clear();
            self.profile = profile;
        }
        if v.display.dock == 3 {
            return false;
        }
        let mut changed = false;
        let found = FOUND.with(|v| v.borrow().clone());
        for (h, tick, index, b) in found {
            let tag = format!("{sig}:{}", if tick { "tick" } else { "quota" });
            let id = h.0 as usize;
            let last = self.tracked.get(&tick).copied();
            let observed = (id, index, b.x.round() as i32, b.y.round() as i32);
            if last == Some(observed) {
                continue;
            }
            let first = last.is_none_or(|p| p.0 != id);
            let (mut target, mut x, mut y) = (index, b.x, b.y);
            if first {
                if let Some(&(n, l, t)) = v.display.widgets.get(&tag).filter(|p| p.0 < s.list.len())
                {
                    target = n;
                    x = l as f32;
                    y = t as f32;
                } else if matches!(v.display.dock, 1 | 2) {
                    target = usize::from(v.display.dock == 1 && s.list.len() > 1);
                    let m = s.list[target];
                    x = if tick {
                        m.w - b.w - 14.
                    } else {
                        m.w - b.w - 292.
                    };
                    y = 22.;
                }
            } else {
                let m = s.list[index];
                x = magnet(x, m.w, super::grid::DX);
                y = magnet(y, m.h, super::grid::DY);
            }
            let m = s.list[target];
            x = x.clamp(0., (m.w - b.w).max(0.));
            y = y.clamp(0., (m.h - b.h).max(0.));
            let desired = (target, x.round() as i32, y.round() as i32);
            if target != index || (b.x - x).abs() > 0.8 || (b.y - y).abs() > 0.8 {
                let (sx, sy) = m.xy(x, y);
                let mut pt = POINT { x: sx, y: sy };
                unsafe {
                    if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() {
                        continue;
                    }
                    if GetWindowLongW(h, GWL_STYLE) as u32 & WS_CHILD.0 != 0 {
                        let Ok(parent) = GetParent(h) else {
                            continue;
                        };
                        if !ScreenToClient(parent, &mut pt).as_bool() {
                            continue;
                        }
                    }
                    if SetWindowPos(
                        h,
                        None,
                        pt.x,
                        pt.y,
                        0,
                        0,
                        SWP_NOACTIVATE
                            | SWP_NOZORDER
                            | SWP_NOSIZE
                            | SWP_NOOWNERZORDER
                            | SWP_ASYNCWINDOWPOS,
                    )
                    .is_err()
                    {
                        continue;
                    }
                }
            }
            self.tracked
                .insert(tick, (id, desired.0, desired.1, desired.2));
            if v.display.widgets.get(&tag) != Some(&desired) {
                v.display.widgets.insert(tag, desired);
                changed = true;
            }
        }
        changed
    }
}
#[cfg(test)]
mod widget_tests {
    use super::*;
    #[test]
    fn preserve_free_motion_and_minimum_slots() {
        let m = Monitor {
            x: 0,
            y: 0,
            w: 800.,
            h: 1200.,
            scale: 2.,
            primary: false,
        };
        let raw = r(100., 20., 155., 172.);
        let a = reserved_slot(m, raw, true);
        let b = reserved_slot(m, raw, false);
        assert_eq!(a.w, b.w);
        assert_eq!(a.h + 10., 2. * (b.h + 10.));
        let first = crate::desktop::grid::start(800., 65.5);
        assert_eq!(magnet(first + 6., 800., 65.5), first);
        assert_eq!(magnet(first + 10., 800., 65.5), first + 10.);
    }
}
