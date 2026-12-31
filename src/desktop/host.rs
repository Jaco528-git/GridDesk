use super::{
    data::*,
    flyout::{self, Command as Act, Entry, choice},
    layout::{self, Layout, Place},
    paint::{Cache, Frame, Part},
    screens::Screens,
    *,
};
use crate::layout::{Style, r};
use std::{
    collections::BTreeSet,
    mem::size_of,
    time::{Duration, Instant},
};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, w},
};
const TRAY: u32 = WM_APP + 24;
const TRAY_ID: u32 = 31;
const TRAY_ACTION: u32 = WM_APP + 25;
const MAP_CHANGED: u32 = WM_APP + 61;
const CLASS: PCWSTR = w!("GridDesk.Rust.Desktop.2.Pane");

unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe {
        if let Some(r) = shell_menu::forward(h, m, w, l) {
            return r;
        }
        match m {
            // NotifyIcon callbacks may be sent directly to the window procedure.
            // Post one internal event, and perform all state changes in Host::dispatch.
            TRAY => {
                if w.0 == TRAY_ID as usize
                    && matches!(
                        l.0 as u32,
                        WM_RBUTTONUP | WM_CONTEXTMENU | WM_LBUTTONUP | NIN_SELECT
                    )
                {
                    let _ = PostMessageW(Some(h), TRAY_ACTION, w, l);
                }
                LRESULT(0)
            }
            WM_CLOSE => {
                session::tell(session::MSG_RESTORE);
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                if Some(h) == session::current() {
                    session::tell(WM_APP + 61);
                }
                LRESULT(0)
            }
            WM_QUERYENDSESSION => LRESULT(1),
            WM_ENDSESSION if w.0 != 0 => {
                let _ = session::end_session();
                LRESULT(0)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }
}
fn register() -> DResult<HICON> {
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let icon = LoadIconW(Some(module), PCWSTR(101usize as *const u16))?;
        for (class, style) in [(session::HUB, WNDCLASS_STYLES(0)), (CLASS, CS_DBLCLKS)] {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hIcon: icon,
                hInstance: module,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: class,
                style,
                ..Default::default()
            };
            if RegisterClassW(&wc) == 0 {
                return Err(windows::core::Error::from_thread().into());
            }
        }
        Ok(icon)
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
fn create(hub: bool) -> DResult<Window> {
    unsafe {
        let ex = WS_EX_TOOLWINDOW
            | if hub {
                WINDOW_EX_STYLE(0)
            } else {
                WS_EX_LAYERED
            };
        let class = if hub { session::HUB } else { CLASS };
        let h = CreateWindowExW(
            ex,
            class,
            w!("GridDesk 2.0"),
            WS_POPUP,
            0,
            0,
            1,
            1,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?;
        Ok(Window(h))
    }
}
fn tray(h: HWND, icon: HICON, message: NOTIFY_ICON_MESSAGE) -> bool {
    unsafe {
        let mut n = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: h,
            uID: TRAY_ID,
            uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
            hIcon: icon,
            uCallbackMessage: TRAY,
            ..Default::default()
        };
        let tip = wide("GridDesk 2.0 · 单击管理应用，右键打开菜单");
        n.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(message, &n).as_bool()
    }
}
struct Pane {
    window: Window,
    place: Place,
    layout: Layout,
    group: Group,
    hover: Option<Part>,
    scroll: f32,
}
impl Pane {
    fn h(&self) -> HWND {
        self.window.0
    }
}
#[derive(Clone)]
enum Drag {
    Arrange {
        index: usize,
        start: POINT,
        source: Part,
        point: POINT,
        started: bool,
    },
    Move {
        index: usize,
        dx: f32,
        dy: f32,
        point: POINT,
        origin: Place,
    },
    Choose {
        index: usize,
        start: POINT,
        ctrl: bool,
        before: BTreeSet<String>,
        started: bool,
    },
    Scroll {
        index: usize,
    },
}
impl Drag {
    fn index(&self) -> usize {
        match *self {
            Self::Arrange { index, .. }
            | Self::Choose { index, .. }
            | Self::Move { index, .. }
            | Self::Scroll { index } => index,
        }
    }
}
struct Host {
    _instance: Option<session::Instance>,
    controller: Window,
    icon: HICON,
    map: Screens,
    lib: Library,
    prefs: Prefs,
    style: Style,
    weather: weather::Weather,
    cache: Cache,
    panes: Vec<Pane>,
    selected: BTreeSet<String>,
    drag: Option<Drag>,
    marquee: Option<RECT>,
    lease: Option<session::Lease>,
    stopping: bool,
    hover: Option<usize>,
    recycle_warning: Option<Instant>,
    last_files: Instant,
    last_apps: Instant,
    docks: screens::DockMemory,
    last_map: Instant,
    last_shell: Instant,
    pending_map: Option<(Screens, Instant)>,
    last_config: Option<std::time::SystemTime>,
    last_refresh: Instant,
    errors: usize,
}
fn modified() -> Option<std::time::SystemTime> {
    local()
        .ok()?
        .join("choices.json")
        .metadata()
        .ok()?
        .modified()
        .ok()
}
fn ctrl() -> bool {
    unsafe { GetKeyState(VK_CONTROL.0 as i32) < 0 }
}
fn cursor() -> POINT {
    let mut pt = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut pt);
    }
    pt
}
fn show(hwnd: HWND) {
    unsafe {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}
fn move_to(h: HWND, b: RECT) -> DResult<()> {
    unsafe {
        SetWindowPos(
            h,
            None,
            b.left,
            b.top,
            b.right - b.left,
            b.bottom - b.top,
            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOOWNERZORDER,
        )?;
    }
    Ok(())
}
impl Host {
    fn prepare(test: bool) -> DResult<Self> {
        let instance = if test {
            None
        } else {
            session::conflict()?;
            Some(session::Instance::create()?)
        };
        let icon = register()?;
        let controller = create(!test)?;
        let lib = Library::load()?;
        let prefs = Prefs::read()?;
        let map = screens::read()?;
        let now = Instant::now();
        let mut me = Self {
            _instance: instance,
            controller,
            icon,
            map,
            lib,
            weather: weather::Weather::new(&prefs.weather),
            prefs,
            style: crate::input::load(),
            cache: Cache::new()?,
            panes: vec![],
            selected: BTreeSet::new(),
            drag: None,
            marquee: None,
            lease: None,
            stopping: false,
            hover: None,
            recycle_warning: None,
            last_files: now,
            last_apps: now,
            docks: Default::default(),
            last_map: now,
            last_shell: now,
            pending_map: None,
            last_config: modified(),
            last_refresh: now,
            errors: 0,
        };
        me.rebuild()?;
        Ok(me)
    }
    fn handles(&self) -> Vec<HWND> {
        self.panes.iter().map(Pane::h).collect()
    }
    fn draw(&mut self, i: usize) -> DResult<()> {
        let pane = &self.panes[i];
        let pos = pane.place;
        let monitor = self.map.list[pos.monitor];
        let rect = monitor.native(pos.b);
        let marquee = self.marquee.and_then(|b| {
            let scale = monitor.scale;
            let area = r(
                (b.left - rect.left) as f32 / scale,
                (b.top - rect.top) as f32 / scale,
                (b.right - b.left) as f32 / scale,
                (b.bottom - b.top) as f32 / scale,
            );
            layout::overlap(r(0., 0., pos.b.w, pos.b.h), area).then_some(area)
        });
        let frame = Frame {
            group: &pane.group,
            layout: &pane.layout,
            style: &self.style,
            scene: &self.prefs.view().name,
            weather: &self.weather.display,
            pending: self.lib.pending(&self.prefs),
            hover: if matches!(self.drag,Some(Drag::Move{index,..}) if index==i) {
                Some(Part::Moving)
            } else {
                pane.hover
            },
            scroll: pane.scroll,
            selection: &self.selected,
            marquee,
            preview: match &self.drag {
                Some(Drag::Arrange {
                    index,
                    source,
                    point,
                    started: true,
                    ..
                }) if *index == i => Some((*source, self.local_point(i, *point))),
                _ => None,
            },
            badge_name: self
                .prefs
                .view()
                .display
                .icons
                .get(&pane.group.name)
                .map(String::as_str),
            recycle_warning: self.recycle_warning.is_some(),
            locked: self.locked(i),
        };
        let pixels = frame.pixels(&mut self.cache, &self.map, pos)?;
        paint::update(pane.h(), rect, &pixels)
    }
    fn locked(&self, i: usize) -> bool {
        self.prefs
            .view()
            .pins
            .get(&self.map.key(&self.panes[i].group.name))
            .copied()
            .or_else(|| {
                self.prefs.position(
                    &self.lib,
                    &self.panes[i].group.name,
                    self.map.list.len() > 1,
                )
            })
            .is_some_and(|pin| pin.locked)
    }
    fn refresh_files(&mut self) -> DResult<()> {
        for i in 0..self.panes.len() {
            if self.panes[i].group.files {
                self.draw(i)?
            }
        }
        Ok(())
    }
    fn rebuild(&mut self) -> DResult<()> {
        let groups = self.lib.collect(&self.prefs)?;
        let plan = layout::plan(&groups, &self.prefs, &self.lib, &self.style, &self.map)?;
        let mut next = Vec::new();
        for (group, (layout, place)) in groups.into_iter().zip(plan) {
            let scroll = self
                .panes
                .iter()
                .find(|p| p.group.name == group.name)
                .map_or(0., |p| super::grid::scroll(&layout, p.scroll));
            next.push(Pane {
                window: create(false)?,
                place,
                layout,
                group,
                hover: None,
                scroll,
            });
        }
        let old = std::mem::replace(&mut self.panes, next);
        self.selected.retain(|k| {
            self.panes
                .iter()
                .any(|p| p.group.files && p.group.items.iter().any(|e| e.id == *k))
        });
        self.hover = None;
        self.marquee = None;
        self.drag = None;
        for i in 0..self.panes.len() {
            if let Err(e) = self.draw(i) {
                self.panes = old;
                return Err(e);
            }
        }
        if self.lease.is_some() {
            self.reveal()?;
        }
        drop(old);
        if self.lease.is_some() {
            let _ = session::set_live_status(
                self.panes.len(),
                self.prefs.scene,
                screens::audit(&self.handles()),
                true,
            );
        }
        self.last_refresh = Instant::now();
        Ok(())
    }
    fn reveal(&self) -> DResult<()> {
        let handles = self.handles();
        if !screens::sync(&handles) {
            return Err("找不到 Windows 桌面层".into());
        }
        for &h in &handles {
            show(h)
        }
        screens::sync(&handles);
        for h in handles {
            if !unsafe { IsWindowVisible(h) }.as_bool() {
                return Err("桌面窗口没有正常显示".into());
            }
        }
        Ok(())
    }
    fn save(&mut self) -> DResult<()> {
        if self.last_config != modified() {
            return self.reload(false);
        }
        self.prefs.save()?;
        self.last_config = modified();
        Ok(())
    }
    fn store_rebuild(&mut self) -> DResult<()> {
        self.selected.clear();
        if let Err(e) = self.rebuild() {
            self.prefs = Prefs::read()?;
            return Err(e);
        }
        self.save()
    }
    fn reload(&mut self, apps: bool) -> DResult<()> {
        self.cancel_drag()?;
        let saved = self.prefs.clone();
        let previous = self.map.clone();
        let last = self.style.clone();
        self.prefs = Prefs::read()?;
        if self.lease.is_some() {
            self.weather.tick(&self.prefs.weather);
        }
        self.style = crate::input::load();
        self.map = screens::read()?;
        if apps || self.prefs.portable_roots != saved.portable_roots {
            self.lib = Library::load_with(&self.prefs)?;
        }
        if let Err(e) = self.rebuild() {
            self.prefs = saved;
            self.map = previous;
            self.style = last;
            return Err(e);
        }
        self.last_config = modified();
        self.pending_map = None;
        Ok(())
    }
    fn pause(&mut self) -> DResult<()> {
        if let Some(guard) = self.lease.as_mut() {
            guard.restore()?;
            self.lease = None;
            self.panes.clear();
            self.selected.clear();
            self.hover = None;
            self.drag = None;
            unsafe {
                SetPropW(
                    self.controller.0,
                    w!("GridDesk.Paused"),
                    Some(HANDLE(1usize as _)),
                )?;
            }
            session::set_live_status(0, self.prefs.scene, false, false)?;
        } else {
            self.reload(true)?;
            let mut lease = session::Lease::open()?;
            if let Err(e) = self.reveal() {
                lease.restore()?;
                self.panes.clear();
                return Err(e);
            }
            self.lease = Some(lease);
            unsafe {
                let _ = RemovePropW(self.controller.0, w!("GridDesk.Paused"));
            }
            session::set_live_status(
                self.panes.len(),
                self.prefs.scene,
                screens::audit(&self.handles()),
                true,
            )?;
        }
        Ok(())
    }
    fn enter(&mut self) -> DResult<()> {
        let hub = self.controller.0;
        if !tray(hub, self.icon, NIM_ADD) {
            return Err("系统托盘图标未就绪，保留原桌面".into());
        }
        if unsafe { SetTimer(Some(hub), 1, 300, None) } == 0 {
            return Err("窗口定时器不可用".into());
        }
        self.lease = Some(session::Lease::open()?);
        self.reveal()?;
        session::set_live_status(
            self.panes.len(),
            self.prefs.scene,
            screens::audit(&self.handles()),
            true,
        )?;
        Ok(())
    }
    fn stop(&mut self) -> DResult<()> {
        let _ = self.cancel_drag();
        if let Some(guard) = &mut self.lease {
            guard.restore()?;
        }
        self.lease = None;
        self.stopping = true;
        let _ = session::set_live_status(0, self.prefs.scene, false, false);
        Ok(())
    }
    fn local_point(&self, i: usize, pt: POINT) -> (f32, f32) {
        let p = self.panes[i].place;
        let m = self.map.list[p.monitor];
        let b = m.native(p.b);
        (
            (pt.x - b.left) as f32 / m.scale,
            (pt.y - b.top) as f32 / m.scale,
        )
    }
    fn set_scroll(&mut self, i: usize, offset: f32) -> DResult<()> {
        let v = &mut self.panes[i];
        let val = super::grid::scroll(&v.layout, offset);
        if v.scroll != val {
            v.scroll = val;
            self.draw(i)?
        }
        Ok(())
    }
    fn select(&mut self, key: Option<String>, toggle: bool) -> DResult<()> {
        if !toggle {
            self.selected.clear()
        }
        if let Some(id) = key
            && (!toggle || !self.selected.remove(&id))
        {
            self.selected.insert(id);
        }
        self.refresh_files()
    }
    fn begin(&mut self, i: usize, part: Part, pt: POINT, dbl: bool) -> DResult<()> {
        let pane = &self.panes[i];
        let (x, y) = self.local_point(i, pt);
        let enable = ctrl();
        match part {
            Part::Pending => return self.act(Act::Pending, None, None),
            Part::Menu => return self.menu(Some(i), None, pt),
            Part::Heading if !self.locked(i) => {
                self.drag = Some(Drag::Move {
                    index: i,
                    dx: x,
                    dy: y,
                    point: pt,
                    origin: pane.place,
                });
                self.draw(i)?;
            }
            Part::Icon(_) | Part::Section(_) if !pane.group.files => {
                if dbl {
                    return Ok(());
                }
                if !self.selected.is_empty() {
                    self.select(None, false)?;
                }
                self.drag = Some(Drag::Arrange {
                    index: i,
                    start: pt,
                    source: part,
                    point: pt,
                    started: false,
                });
            }
            Part::Icon(n) => {
                let item = pane.group.items[n].clone();
                if dbl && !enable {
                    return actions::open(&item, false);
                }
                let before = self.selected.clone();
                self.select(Some(item.id), enable)?;
                self.drag = Some(Drag::Choose {
                    index: i,
                    start: pt,
                    ctrl: enable,
                    before,
                    started: false,
                });
            }
            Part::Content if pane.group.files => {
                let before = self.selected.clone();
                self.select(None, enable)?;
                self.drag = Some(Drag::Choose {
                    index: i,
                    start: pt,
                    ctrl: enable,
                    before,
                    started: false,
                });
            }
            Part::Track => {
                self.drag = Some(Drag::Scroll { index: i });
                self.motion(pt)?;
            }
            Part::Scene => {
                let bounds = self.map.list[pane.place.monitor].native(pane.place.b);
                let anchor = POINT {
                    x: bounds.left + (bounds.right - bounds.left) / 2,
                    y: bounds.bottom + 2,
                };
                return self.scene_menu(anchor);
            }
            _ => {}
        }
        if self.drag.is_some() {
            unsafe {
                let _ = SetCapture(self.panes[i].h());
            }
        }
        Ok(())
    }
    fn motion(&mut self, pt: POINT) -> DResult<()> {
        let Some(drag) = self.drag.clone() else {
            return Ok(());
        };
        let i = drag.index();
        match drag {
            Drag::Arrange {
                start,
                started,
                source,
                ..
            } => {
                let scale = self.map.list[self.panes[i].place.monitor].scale;
                let started = started
                    || (pt.x - start.x).abs().max((pt.y - start.y).abs()) as f32 >= 4. * scale;
                self.drag = Some(Drag::Arrange {
                    index: i,
                    start,
                    source,
                    point: pt,
                    started,
                });
                if started {
                    self.draw(i)?;
                }
            }
            Drag::Scroll { .. } => {
                let (_, y) = self.local_point(i, pt);
                let pane = &self.panes[i];
                self.set_scroll(
                    i,
                    (y - layout::HEADER) / (pane.layout.h - layout::HEADER)
                        * pane.layout.max_scroll(),
                )?;
            }
            Drag::Choose {
                start,
                ctrl,
                before,
                started,
                ..
            } => {
                if !started && (start.x - pt.x).abs() + (start.y - pt.y).abs() < 9 {
                    return Ok(());
                }
                if let Some(Drag::Choose { started, .. }) = &mut self.drag {
                    *started = true;
                }
                let b = RECT {
                    left: pt.x.min(start.x),
                    top: pt.y.min(start.y),
                    right: pt.x.max(start.x),
                    bottom: pt.y.max(start.y),
                };
                self.marquee = Some(b);
                let mut chosen = if ctrl { before } else { BTreeSet::new() };
                for pane in &self.panes {
                    if !pane.group.files {
                        continue;
                    }
                    let pos = pane.place;
                    let m = self.map.list[pos.monitor];
                    let (x, y) = m.dip(b.left, b.top);
                    let (rx, by) = m.dip(b.right, b.bottom);
                    let mask = r(x - pos.b.x, y - pos.b.y, rx - x, by - y);
                    for tile in &pane.layout.slots {
                        let cell = tile.b.shift(0., -pane.scroll).pad(3.);
                        let top = cell.y.max(layout::HEADER);
                        let bottom = cell.bottom().min(pos.b.h - 3.);
                        if top < bottom
                            && layout::overlap(mask, r(cell.x, top, cell.w, bottom - top))
                        {
                            let id = pane.group.items[tile.i].id.clone();
                            if !chosen.remove(&id) {
                                chosen.insert(id);
                            }
                        }
                    }
                }
                self.selected = chosen;
                self.refresh_files()?;
            }
            Drag::Move {
                dx,
                dy,
                point,
                origin,
                ..
            } => {
                if self.panes[i].place == origin
                    && (pt.x - point.x).abs() + (pt.y - point.y).abs() < 7
                {
                    return Ok(());
                }
                let monitor = if self.prefs.view().display.single {
                    0
                } else {
                    self.map.containing(pt.x, pt.y)
                };
                let m = self.map.list[monitor];
                let (x, y) = m.dip(pt.x, pt.y);
                let hint = r(x - dx, y - dy, origin.b.w, origin.b.h);
                let taken = self
                    .panes
                    .iter()
                    .enumerate()
                    .filter_map(|(k, p)| (k != i).then_some(p.place))
                    .collect::<Vec<_>>();
                let target = layout::nearest(&self.map, monitor, hint, &taken).unwrap_or(origin);
                if target != self.panes[i].place {
                    let rescale = self.map.list[self.panes[i].place.monitor].scale
                        != self.map.list[target.monitor].scale;
                    self.panes[i].place = target;
                    if rescale {
                        self.draw(i)?;
                    } else {
                        move_to(
                            self.panes[i].h(),
                            self.map.list[target.monitor].native(target.b),
                        )?;
                    }
                }
            }
        }
        Ok(())
    }
    fn finish(&mut self, cancel: bool) -> DResult<()> {
        let Some(drag) = self.drag.take() else {
            return Ok(());
        };
        let i = drag.index();
        unsafe {
            if GetCapture() == self.panes[i].h() {
                let _ = ReleaseCapture();
            }
        }
        match drag {
            Drag::Arrange {
                started,
                source,
                point,
                ..
            } => {
                let at = self.local_point(i, point);
                let pane = &self.panes[i];
                if !cancel
                    && !started
                    && let Part::Icon(n) = source
                    && paint::hit(&pane.layout, &pane.group, at, pane.scroll) == source
                {
                    return actions::open(&pane.group.items[n], false);
                }
                if !cancel && started {
                    if self.last_config != modified() {
                        return self.reload(false);
                    }
                    if super::arrange::apply(
                        self.prefs.view_mut(),
                        &pane.group,
                        &pane.layout,
                        pane.scroll,
                        source,
                        at,
                    ) {
                        return self.store_rebuild();
                    }
                }
                self.draw(i)?;
            }
            Drag::Choose { before, .. } => {
                self.marquee = None;
                if cancel {
                    self.selected = before;
                }
                self.refresh_files()?;
            }
            Drag::Move { origin, .. } => {
                let target = if cancel { origin } else { self.panes[i].place };
                self.panes[i].place = target;
                self.draw(i)?;
                if !cancel && target != origin {
                    self.pin(i, false)?
                }
            }
            Drag::Scroll { .. } => {}
        }
        Ok(())
    }
    fn cancel_drag(&mut self) -> DResult<()> {
        self.finish(true)
    }
    fn pin(&mut self, i: usize, locked: bool) -> DResult<()> {
        let key = self.map.key(&self.panes[i].group.name);
        let mut pin = self.panes[i].place.pin(&self.map);
        pin.locked = locked;
        self.prefs.view_mut().pins.insert(key, pin);
        self.save()?;
        self.draw(i)
    }

    fn selected_items(&self) -> Vec<Item> {
        self.panes
            .iter()
            .filter(|p| p.group.files)
            .flat_map(|p| p.group.items.iter())
            .filter(|e| self.selected.contains(&e.id))
            .cloned()
            .collect()
    }
    fn scene_menu(&mut self, pt: POINT) -> DResult<()> {
        self.cancel_drag()?;
        let m = self.map.list[self.map.containing(pt.x, pt.y)];
        let per = (((m.h - 28.) / 32.).floor() as usize)
            .saturating_sub(3)
            .clamp(1, 10);
        let mut start = self.prefs.scene / per * per;
        loop {
            let mut options = Vec::new();
            if start > 0 {
                options.push(choice(Act::Previous, "上一页"));
            }
            for (i, view) in self.prefs.views.iter().enumerate().skip(start).take(per) {
                let prefix = if self.prefs.scene == i { "✓ " } else { "   " };
                options.push(Entry(Act::Scene(i), format!("{prefix}{}", view.name)));
            }
            if start + per < self.prefs.views.len() {
                options.push(choice(Act::Next, "下一页"));
            }
            options.push(choice(Act::Scenes, "管理场景与天气…"));
            match flyout::pick(&self.map, pt, &options)? {
                Some(Act::Previous) => start = start.saturating_sub(per),
                Some(Act::Next) => start += per,
                Some(act) => {
                    self.act(act, None, None)?;
                    break;
                }
                None => break,
            }
        }
        self.set_hover(None, None)
    }
    fn menu(&mut self, pane: Option<usize>, idx: Option<usize>, pt: POINT) -> DResult<()> {
        self.cancel_drag()?;
        let mut choices = vec![];
        if let Some(i) = pane
            && let Some(n) = idx
        {
            let e = self.panes[i].group.items[n].clone();
            if e.kind.is_some() && !self.selected.contains(&e.id) {
                self.select(Some(e.id), false)?
            }
            if e.kind.is_some() {
                let selected = self.selected_items();
                if let Some(act) = shell_menu::choose(self.panes[i].h(), pt, &selected)? {
                    self.act(act, pane, idx)?;
                }
                self.set_hover(None, None)?;
                return Ok(());
            }
            choices.push(choice(Act::Open, "打开"));
            if !shell_app(&e.path) && steam::uri_id(&e.path).is_none() {
                choices.push(choice(Act::Locate, "在文件夹中显示"))
            }
            choices.push(choice(Act::HideItem, "在当前场景隐藏"));
            choices.push(choice(Act::Subgroup, "移动到小组…"));
            choices.push(choice(Act::Reclass, "更改大类…"));
        } else if let Some(i) = pane
            && !self.panes[i].group.control()
        {
            let files = self.panes[i].group.files;
            choices.push(choice(
                if files { Act::Files } else { Act::Manage },
                if files {
                    "查看全部文件"
                } else {
                    "选择要展示的应用"
                },
            ));
            choices.push(choice(Act::CardPrefs, "排版、宽度与图标…"));
            choices.push(choice(Act::Rows(0), "卡片高度…"));
            choices.push(choice(
                Act::Lock,
                if self.locked(i) {
                    "允许拖动"
                } else {
                    "锁定当前位置"
                },
            ));
            if self.map.list.len() > 1 {
                choices.push(choice(
                    Act::Move,
                    if self.panes[i].place.monitor == 0 {
                        "移到副屏"
                    } else {
                        "移到主屏"
                    },
                ))
            }
            choices.push(choice(Act::HideGroup, "隐藏这组"));
            choices.push(choice(Act::Settings, "卡片外观…"));
            choices.push(choice(Act::Refresh, "刷新桌面"));
            choices.push(choice(Act::Return, "退出并还原桌面"));
        } else {
            let count = self.lib.pending(&self.prefs);
            choices.push(choice(Act::Manage, "GridDesk 设置…"));
            if count > 0 {
                choices.push(Entry(Act::Pending, format!("待归入   {count}")));
            }
            choices.push(choice(Act::Files, "桌面和下载…"));
            choices.push(choice(Act::Settings, "卡片外观…"));
            choices.push(choice(Act::PickScene, "切换场景…"));
            choices.push(choice(Act::Scenes, "管理场景与天气…"));
            if self.prefs.weather.enabled() {
                choices.push(choice(Act::RefreshSky, "刷新天气  ·  Open-Meteo"));
            }
            choices.push(choice(
                Act::ToggleDownloads,
                if self.prefs.downloads.unwrap_or(self.lib.downloads) {
                    "隐藏下载目录"
                } else {
                    "显示下载目录"
                },
            ));
            choices.push(choice(
                Act::ToggleFiles,
                if self
                    .prefs
                    .view()
                    .automatic_files
                    .unwrap_or(self.prefs.view().origin(&self.lib).files)
                {
                    "当前场景只显示指定文件"
                } else {
                    "自动显示当前场景的文件"
                },
            ));
            choices.push(choice(
                Act::Pause,
                if self.lease.is_some() {
                    "暂停并还原桌面"
                } else {
                    "恢复桌面卡片"
                },
            ));
            choices.push(choice(Act::UndoHide, "恢复隐藏的组和文件"));
            choices.push(choice(Act::Reset, "当前场景自动排版"));
            choices.push(choice(Act::Refresh, "刷新桌面"));
            choices.push(choice(Act::Return, "退出并还原桌面"));
        }
        let picked = if pane.is_none() {
            shell_menu::tray(self.controller.0, pt, &choices)?
        } else {
            flyout::pick(&self.map, pt, &choices)?
        };
        if let Some(act) = picked {
            self.act(act, pane, idx)?;
        }
        self.set_hover(None, None)?;
        Ok(())
    }
    fn act(&mut self, act: Act, pane: Option<usize>, idx: Option<usize>) -> DResult<()> {
        let item = pane.and_then(|i| idx.map(|n| self.panes[i].group.items[n].clone()));
        let group = pane
            .map(|i| self.panes[i].group.name.clone())
            .unwrap_or_default();
        match act {
            Act::Scenes => {
                session::child(&["--scenes"])?;
            }
            Act::Pending => {
                session::child(&["--pending"])?;
            }
            Act::PickScene => self.scene_menu(cursor())?,
            Act::RefreshSky => {
                self.weather.refresh();
                self.weather.tick(&self.prefs.weather);
            }
            Act::Previous | Act::Next => {}
            Act::Manage => {
                session::child(&["--apps"])?;
            }
            Act::Files => {
                session::child(&["--local"])?;
            }
            Act::Settings => {
                session::child(&["--style"])?;
            }
            Act::Open | Act::Locate => {
                if let Some(ref e) = item {
                    actions::open(e, act == Act::Locate)?;
                }
            }
            Act::Pause => self.pause()?,
            Act::Return => {
                self.stop()?;
            }
            Act::Scene(n) => {
                if n < self.prefs.views.len() && n != self.prefs.scene {
                    self.prefs.scene = n;
                    self.store_rebuild()?
                }
            }
            Act::Refresh => {
                self.reload(true)?;
            }
            Act::Reset => {
                let sig = self.map.signature();
                let prefix = format!("{sig}:");
                let v = self.prefs.view_mut();
                v.resets.insert(sig);
                v.pins.retain(|k, _| !k.starts_with(&prefix));
                v.rows.retain(|k, _| !k.starts_with(&prefix));
                self.store_rebuild()?;
            }
            Act::ToggleDownloads => {
                self.prefs.downloads = Some(!self.prefs.downloads.unwrap_or(self.lib.downloads));
                self.store_rebuild()?;
            }
            Act::ToggleFiles => {
                let now = self
                    .prefs
                    .view()
                    .automatic_files
                    .unwrap_or(self.prefs.view().origin(&self.lib).files);
                self.prefs.view_mut().file_rules.clear();
                self.prefs.view_mut().automatic_files = Some(!now);
                self.store_rebuild()?;
            }
            Act::HideGroup => {
                if group != BAR {
                    self.prefs.view_mut().hidden.insert(group);
                    self.store_rebuild()?;
                }
            }
            Act::HideItem => {
                if let Some(e) = item {
                    if e.kind.is_some() {
                        self.prefs
                            .view_mut()
                            .hidden_files
                            .extend(self.selected.iter().cloned());
                    } else {
                        self.prefs.choose(&e.id, false);
                    }
                    self.store_rebuild()?;
                }
            }
            Act::UndoHide => {
                let v = self.prefs.view_mut();
                v.hidden.clear();
                v.hidden_files.clear();
                self.store_rebuild()?;
            }
            Act::Remove => {
                let result = actions::recycle(&self.selected_items());
                self.selected.clear();
                self.recycle_warning = result.err().map(|_| Instant::now());
                if self.rebuild().is_err() {
                    self.recycle_warning = Some(Instant::now());
                    if let Some(i) = self.panes.iter().position(|p| p.group.control()) {
                        let _ = self.draw(i);
                    }
                }
            }
            Act::Rows(_) => {
                let opts = [
                    choice(Act::Rows(0), "自动调整"),
                    choice(Act::Rows(1), "单行"),
                    choice(Act::Rows(2), "两行"),
                    choice(Act::Rows(3), "三行"),
                    choice(Act::Rows(4), "四行"),
                    choice(Act::Rows(6), "展开到六行"),
                ];
                if let Some(Act::Rows(n)) = flyout::pick(&self.map, cursor(), &opts)? {
                    let group = self.map.key(&group);
                    let rows = &mut self.prefs.view_mut().rows;
                    if n == 0 {
                        rows.remove(&group);
                    } else {
                        rows.insert(group, n);
                    }
                    self.store_rebuild()?;
                }
            }
            Act::Lock => {
                if let Some(i) = pane {
                    self.pin(i, !self.locked(i))?
                }
            }
            Act::Move => {
                if let Some(i) = pane
                    && self.map.list.len() > 1
                {
                    let p = self.panes[i].place;
                    let taken = self
                        .panes
                        .iter()
                        .enumerate()
                        .filter_map(|(j, c)| (i != j).then_some(c.place))
                        .collect::<Vec<_>>();
                    if let Some(target) =
                        layout::nearest(&self.map, usize::from(p.monitor == 0), p.b, &taken)
                    {
                        self.panes[i].place = target;
                        self.pin(i, false)?;
                    } else {
                        return Err("目标屏幕暂时放不下这张卡片，试试减小卡片高度。".into());
                    }
                }
            }
            Act::CardPrefs => {
                session::child(&["--apps", "--card-name", &group])?;
            }
            Act::Subgroup => {
                if let Some(e) = item {
                    session::child(&["--apps", "--subgroup", &e.id])?;
                }
            }
            Act::Reclass => {
                if let Some(e) = item {
                    let opts: Vec<_> = APP_GROUPS
                        .iter()
                        .enumerate()
                        .map(|(i, n)| choice(Act::Rows(i as u8), n))
                        .collect();
                    if let Some(Act::Rows(n)) = flyout::pick(&self.map, cursor(), &opts)? {
                        self.prefs
                            .categories
                            .insert(e.id, APP_GROUPS[n as usize].to_owned());
                        self.store_rebuild()?;
                    }
                }
            }
        }
        Ok(())
    }
    fn set_hover(&mut self, which: Option<usize>, over: Option<Part>) -> DResult<()> {
        if let Some(i) = self.hover
            && Some(i) != which
            && i < self.panes.len()
        {
            self.panes[i].hover = None;
            self.draw(i)?;
        }
        self.hover = which;
        if let Some(i) = which
            && self.panes[i].hover != over
        {
            self.panes[i].hover = over;
            self.draw(i)?
        }
        Ok(())
    }
    fn tick(&mut self) -> DResult<()> {
        if self.lease.is_none() {
            return Ok(());
        }
        if self.lease.as_mut().is_some_and(|g| !g.alive()) {
            self.stop()?;
            return Err("恢复助手已停止，Windows 桌面已还原。".into());
        }
        let valid = screens::sync(&self.handles());
        if self.drag.is_some() {
            if self
                .drag
                .as_ref()
                .is_some_and(|d| self.panes[d.index()].h() != unsafe { GetCapture() })
            {
                self.cancel_drag()?
            } else if let Some(Drag::Arrange {
                index,
                point,
                started: true,
                ..
            }) = self.drag
            {
                let (x, y) = self.local_point(index, point);
                let pane = &self.panes[index];
                if pane.layout.scrolling() && super::arrange::inside(&pane.layout, (x, y)) {
                    let direction = if y < pane.layout.body + 16. {
                        -1.
                    } else if y > pane.layout.h - 19. {
                        1.
                    } else {
                        0.
                    };
                    self.set_scroll(index, pane.scroll + direction * 42.)?;
                }
            }
            return Ok(());
        }
        if self
            .recycle_warning
            .is_some_and(|at| at.elapsed() >= Duration::from_secs(5))
        {
            self.recycle_warning = None;
            if let Some(i) = self.panes.iter().position(|p| p.group.control()) {
                self.draw(i)?;
            }
        }
        if self.last_map.elapsed() >= Duration::from_millis(700) {
            self.last_map = Instant::now();
            if let Ok(map) = screens::read() {
                if self.last_config == modified() && self.docks.update(&map, self.prefs.view_mut())
                {
                    self.save()?;
                }
                if self.map == map {
                    self.pending_map = None;
                } else if self.pending_map.as_ref().is_some_and(|(prev, time)| {
                    *prev == map && time.elapsed() > Duration::from_millis(420)
                }) {
                    self.reload(false)?;
                } else {
                    self.pending_map = Some((map, Instant::now()));
                }
            }
            if self.last_config != modified() {
                self.reload(false)?;
            }
        }
        if self.weather.tick(&self.prefs.weather)
            && let Some(index) = self.panes.iter().position(|p| p.group.control())
        {
            self.draw(index)?;
        }
        if self.last_shell.elapsed() >= Duration::from_secs(4) {
            self.last_shell = Instant::now();
            if !valid || session::conflict().is_err() || !session::hidden().unwrap_or(true) {
                self.stop()?;
                return Ok(());
            }
            if !tray(self.controller.0, self.icon, NIM_MODIFY) {
                let _ = tray(self.controller.0, self.icon, NIM_ADD);
            }
        }
        if self.last_files.elapsed() > Duration::from_secs(4) {
            self.last_files = Instant::now();
            if self.last_apps.elapsed() > Duration::from_secs(70) {
                self.last_apps = Instant::now();
                let count = self.lib.pending(&self.prefs);
                self.lib = Library::load()?;
                if self.lib.pending(&self.prefs) != count
                    && let Some(i) = self.panes.iter().position(|p| p.group.control())
                {
                    self.draw(i)?;
                }
            }
            let updated = self.lib.collect(&self.prefs)?;
            if self.panes.iter().map(|v| &v.group).ne(updated.iter()) {
                self.rebuild()?;
            }
        }
        Ok(())
    }
    fn dispatch(&mut self, msg: &MSG) -> DResult<()> {
        if msg.hwnd == self.controller.0 {
            match msg.message {
                session::MSG_RESTORE => self.stop()?,
                screens::STACK => {
                    screens::sync(&self.handles());
                }
                session::MSG_PAUSE => self.pause()?,
                session::MSG_REFRESH => {
                    if self.lease.is_none() {
                        self.pause()?
                    } else {
                        self.reload(true)?
                    }
                }
                MAP_CHANGED => {
                    self.last_map = Instant::now() - Duration::from_secs(2);
                    self.pending_map = None;
                }
                session::MSG_SETTINGS => {
                    session::child(&["--apps"])?;
                }
                WM_TIMER => self.tick()?,
                TRAY_ACTION => match msg.lParam.0 as u32 {
                    WM_LBUTTONUP | NIN_SELECT => self.act(Act::Manage, None, None)?,
                    WM_RBUTTONUP | WM_CONTEXTMENU => self.menu(None, None, cursor())?,
                    _ => {}
                },
                _ => {}
            }
            return Ok(());
        }
        let Some(i) = self.panes.iter().position(|p| p.h() == msg.hwnd) else {
            return Ok(());
        };
        let pt = msg.pt;
        let pos = self.local_point(i, pt);
        let pane = &self.panes[i];
        let part = if pane.group.control()
            && paint::pending_area(&pane.layout).is_some_and(|b| b.has(pos))
            && self.lib.pending(&self.prefs) > 0
        {
            Part::Pending
        } else {
            paint::hit(&pane.layout, &pane.group, pos, pane.scroll)
        };
        match msg.message {
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                self.begin(i, part, pt, msg.message == WM_LBUTTONDBLCLK)?;
            }
            WM_LBUTTONUP => {
                if self.drag.is_some() {
                    if unsafe { GetCapture() }
                        != self.panes[self.drag.as_ref().unwrap().index()].h()
                    {
                        return self.cancel_drag();
                    }
                    let click_weather = pane.group.control()
                        && matches!(&self.drag,Some(Drag::Move{point,..}) if (point.x-pt.x).abs()+(point.y-pt.y).abs()<7);
                    self.motion(pt)?;
                    self.finish(false)?;
                    if click_weather {
                        self.act(Act::Scenes, None, None)?;
                    }
                }
            }
            WM_RBUTTONUP => {
                let item = if let Part::Icon(n) = part {
                    Some(n)
                } else {
                    None
                };
                self.menu(Some(i), item, pt)?;
            }
            WM_MOUSEMOVE => {
                let mut req = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: msg.hwnd,
                    dwHoverTime: 0,
                };
                unsafe {
                    let _ = TrackMouseEvent(&mut req);
                }
                if self.drag.is_some() {
                    self.motion(pt)?;
                } else {
                    self.set_hover(Some(i), Some(part))?;
                    let shape = if matches!(part, Part::Section(_))
                        || (part == Part::Heading && !self.locked(i))
                    {
                        IDC_SIZEALL
                    } else if part == Part::Content {
                        IDC_ARROW
                    } else {
                        IDC_HAND
                    };
                    unsafe {
                        if let Ok(c) = LoadCursorW(None, shape) {
                            SetCursor(Some(c));
                        }
                    }
                }
            }
            0x02A3 if self.hover == Some(i) => {
                self.set_hover(None, None)?;
            }
            WM_MOUSEWHEEL => {
                let delta = (msg.wParam.0 >> 16) as i16 as f32;
                let step = if pane.group.files { 82. } else { 66. };
                let step = pane.layout.slots.first().map_or(step, |v| v.b.h);
                self.set_scroll(
                    i,
                    pane.scroll - delta.signum() * (delta.abs() / 120.).max(1.) * step,
                )?;
            }
            WM_KEYDOWN => match VIRTUAL_KEY(msg.wParam.0 as u16) {
                VK_ESCAPE => {
                    if self.drag.is_some() {
                        self.cancel_drag()?
                    } else {
                        self.select(None, false)?
                    }
                }
                VK_F5 => self.reload(true)?,
                VK_APPS | VK_F10
                    if !self.selected.is_empty()
                        && (msg.wParam.0 as u16 == VK_APPS.0
                            || unsafe { GetKeyState(VK_SHIFT.0 as i32) } < 0) =>
                {
                    if let Some(tile) = pane
                        .layout
                        .slots
                        .iter()
                        .find(|t| self.selected.contains(&pane.group.items[t.i].id))
                    {
                        let m = self.map.list[pane.place.monitor];
                        let (x, y) = m.xy(
                            pane.place.b.x + tile.b.cx(),
                            pane.place.b.y
                                + (tile.b.cy() - pane.scroll).clamp(layout::HEADER, pane.layout.h),
                        );
                        self.menu(Some(i), Some(tile.i), POINT { x, y })?;
                    }
                }
                VK_DELETE
                    if pane.group.files
                        && self.drag.is_none()
                        && (msg.lParam.0 & (1 << 30)) == 0
                        && !self.selected.is_empty()
                        && unsafe { GetKeyState(VK_SHIFT.0 as i32) } >= 0 =>
                {
                    self.act(Act::Remove, None, None)?
                }
                VK_RETURN if self.selected.len() == 1 => {
                    if let Some(e) = self.selected_items().first() {
                        actions::open(e, false)?
                    }
                }
                VK_A if ctrl() && pane.group.files => {
                    self.selected = pane.group.items.iter().map(|e| e.id.clone()).collect();
                    self.refresh_files()?;
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }
    fn run(&mut self) -> DResult<()> {
        self.enter()?;
        let _watch = screens::Watch::new();
        while !self.stopping {
            let mut msg = MSG::default();
            let status = unsafe { GetMessageW(&mut msg, None, 0, 0).0 };
            if status <= 0 {
                break;
            }
            if msg.message == WM_TIMER
                || msg.hwnd == self.controller.0
                || self.panes.iter().any(|v| v.h() == msg.hwnd)
            {
                if let Err(e) = self.dispatch(&msg) {
                    if msg.message == WM_TIMER {
                        self.errors += 1;
                        if self.errors >= 4 {
                            let _ = self.stop();
                            return Err(e);
                        }
                    } else {
                        actions::tell(&e.to_string())
                    }
                } else if msg.message == WM_TIMER && self.last_refresh.elapsed().as_secs() < 1 {
                    self.errors = 0
                }
            }
            if !self.stopping && unsafe { IsWindow(Some(msg.hwnd)) }.as_bool() {
                unsafe {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        self.stop()
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        if let Some(lease) = &mut self.lease {
            let _ = lease.restore();
        }
        let _ = tray(self.controller.0, self.icon, NIM_DELETE);
    }
}
pub fn login() -> DResult<()> {
    if session::current().is_some() {
        return Ok(());
    }
    let mut h = Host::prepare(false)?;
    if let Some(id) = h.prefs.login_scene
        && let Some(i) = h.prefs.views.iter().position(|v| v.key == id)
        && i != h.prefs.scene
    {
        h.prefs.scene = i;
        h.store_rebuild()?;
    }
    h.run()
}
pub fn run() -> DResult<()> {
    if session::tell(session::MSG_REFRESH) {
        return Ok(());
    }
    Host::prepare(false)?.run()
}
pub fn verify_menus() -> DResult<()> {
    let _ = register()?;
    let h = create(false)?;
    unsafe {
        for direct in [true, false] {
            for m in [WM_RBUTTONUP, WM_CONTEXTMENU, WM_LBUTTONUP] {
                let mut msg = MSG::default();
                let id = WPARAM(TRAY_ID as usize);
                let evt = LPARAM(m as isize);
                if direct {
                    let _ = SendMessageW(h.0, TRAY, Some(id), Some(evt));
                } else {
                    PostMessageW(Some(h.0), TRAY, id, evt)?;
                    if !PeekMessageW(&mut msg, Some(h.0), TRAY, TRAY, PM_REMOVE).as_bool() {
                        return Err("没有收到托盘测试消息".into());
                    }
                    DispatchMessageW(&msg);
                }
                if !PeekMessageW(&mut msg, Some(h.0), TRAY_ACTION, TRAY_ACTION, PM_REMOVE).as_bool()
                    || msg.lParam != evt
                    || PeekMessageW(&mut msg, Some(h.0), TRAY_ACTION, TRAY_ACTION, PM_REMOVE)
                        .as_bool()
                {
                    return Err("托盘回调未抵达或重复".into());
                }
            }
        }
    }
    println!("PASS tray sent and posted callbacks, exactly once");
    shell_menu::verify(h.0)
}
pub fn offline() -> DResult<()> {
    let mut h = Host::prepare(true)?;
    let before = session::hidden()?;
    for i in 0..h.prefs.views.len() {
        h.prefs.scene = i;
        h.rebuild()?;
        for j in 0..h.panes.len() {
            let p = &h.panes[j];
            if unsafe { IsWindowVisible(p.h()) }.as_bool() {
                return Err("离屏测试意外显示".into());
            }
            let origin = p.place;
            let m = h.map.list[origin.monitor];
            let (x, y) = m.xy(origin.b.x + 8., origin.b.y + 10.);
            h.drag = Some(Drag::Move {
                index: j,
                dx: 8.,
                dy: 10.,
                point: POINT { x, y },
                origin,
            });
            h.motion(POINT {
                x: x + 172,
                y: y + 124,
            })?;
            let landed = h.panes[j].place;
            if (landed.b.w, landed.b.h) != (origin.b.w, origin.b.h)
                || !super::grid::contains(h.map.list[landed.monitor], landed.b)
            {
                return Err("吸附改变了卡片占位".into());
            }
            h.motion(POINT { x, y })?;
            if h.panes[j].place != origin {
                return Err("拖回原格定位错误".into());
            }
            h.motion(POINT {
                x: x + 172,
                y: y + 124,
            })?;
            h.cancel_drag()?;
            if h.panes[j].place != origin {
                return Err("未还原原有位置".into());
            }
            let max = h.panes[j].layout.max_scroll();
            if max > 0. {
                h.set_scroll(j, max)?;
                h.set_scroll(j, 0.)?
            }
            if let Some(tile) = h.panes[j].layout.slots.first() {
                let pane = &h.panes[j];
                if paint::hit(&pane.layout, &pane.group, (tile.b.cx(), tile.b.cy()), 0.)
                    != Part::Icon(tile.i)
                {
                    return Err("图标定位错位".into());
                }
                if !pane.group.files {
                    let (x, y) = m.xy(origin.b.x + tile.b.cx(), origin.b.y + tile.b.cy());
                    let icon = Part::Icon(tile.i);
                    h.begin(j, icon, POINT { x, y }, false)?;
                    h.motion(POINT {
                        x: x + 32,
                        y: y + 8,
                    })?;
                    if !matches!(h.drag, Some(Drag::Arrange { started: true, .. })) {
                        return Err("拖动未开始".into());
                    }
                    h.cancel_drag()?;
                }
            }
        }
        println!(
            "PASS offline scene={i} pane_count={} icon_cache={:?}",
            h.panes.len(),
            h.cache.stats()
        );
    }
    if before != session::hidden()? {
        return Err("桌面发生意外变化".into());
    }
    println!(
        "PASS hidden card windows, grid drag, fixed spans, Escape, hit testing and scrolling, desktop unchanged"
    );
    Ok(())
}
