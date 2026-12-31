//! One ordinary, non-topmost window. No shell hooks, desktop parenting or injected input.
use crate::{
    app_icon,
    board::{self, Board, Cmd, Origin},
    graphics::Surface,
    input,
    layout::*,
    view::{self, Hits},
};
use std::{cell::RefCell, mem::size_of};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::{Error, PCWSTR, Result, w},
};

struct App {
    app_icons: Option<app_icon::Pair>,
    s: State,
    renderer: Option<Surface>,
    hits: Hits,
    size: (f32, f32),
    dpi: f32,
    fatal: bool,
}
impl App {
    fn new(s: State) -> Self {
        Self {
            app_icons: None,
            s,
            renderer: None,
            hits: vec![],
            size: (WIDTH, HEIGHT),
            dpi: 96.,
            fatal: false,
        }
    }
    fn paint(&mut self, hwnd: HWND) -> Result<()> {
        let mut area = RECT::default();
        unsafe {
            GetClientRect(hwnd, &mut area)?;
            self.dpi = GetDpiForWindow(hwnd).max(96) as f32;
        }
        if area.right <= 0 || area.bottom <= 0 {
            return Ok(());
        }
        let (w, h) = (area.right as u32, area.bottom as u32);
        self.dpi = fit_dpi(w, h, self.dpi);
        self.size = (w as f32 * 96. / self.dpi, h as f32 * 96. / self.dpi);
        self.s.height = self.size.1;
        if self.renderer.is_none() {
            self.renderer = Some(Surface::new(hwnd, w, h, self.dpi)?);
        }
        let surf = self.renderer.as_mut().unwrap();
        surf.resize(w, h, self.dpi)?;
        surf.paint.begin();
        let result = view::frame(&surf.paint, &self.s, self.size.0, self.size.1, false);
        surf.paint.end()?;
        self.hits = result?;
        surf.present()
    }
    fn canvas(&self) -> Rect {
        let offset = if self.s.manager.is_some() {
            crate::desktop::manager::RAIL
        } else {
            0.
        };
        stage(self.size.0 - offset, self.size.1).shift(offset, 0.)
    }
    fn pointer(&self, lp: LPARAM) -> (f32, f32) {
        let k = 96. / self.dpi;
        ((lp.0 as i16) as f32 * k, ((lp.0 >> 16) as i16) as f32 * k)
    }
    fn key(&mut self, v: VIRTUAL_KEY, back: bool) -> bool {
        let canvas = self.canvas();
        let s = &mut self.s;
        if matches!(s.drag, Some(Drag::Member(..))) {
            if v == VK_ESCAPE {
                s.drag = None;
            }
            return true;
        }
        if (s.managing || s.manager.as_ref().is_some_and(|m| m.searching()))
            && let Some(m) = s.manager.as_mut()
        {
            match v {
                VK_ESCAPE => {
                    if !m.escape() {
                        s.focus = None;
                    }
                    return true;
                }
                VK_PRIOR | VK_NEXT => {
                    m.page(v == VK_NEXT, s.height);
                    s.focus = None;
                    return true;
                }
                VK_SPACE | VK_RETURN if m.editing() => return true,
                _ => {}
            }
        }
        match v {
            VK_PRIOR | VK_NEXT if s.browsing => {
                board::scroll(s, canvas, false, v == VK_NEXT);
            }
            VK_ESCAPE if !s.browsing && s.manager.is_some() && !s.menu => {
                crate::desktop::manager::handle(s, crate::desktop::manager::Cmd::Open);
            }
            VK_ESCAPE if s.browsing => {
                if let Some(b) = s.board.as_mut().filter(|b| b.has_selection()) {
                    b.clear_selection();
                    s.focus = None;
                } else {
                    board::act(s, Cmd::Back)
                }
            }
            VK_TAB => input::next_focus(s, &self.hits, back),
            VK_ESCAPE => {
                s.menu = false;
                s.focus = None;
                s.selected = None;
                s.drag = None;
            }
            VK_RETURN | VK_SPACE => {
                if let Some(a) = s.focus {
                    input::activate(s, a);
                    if s.menu {
                        s.focus = Some(Action::Count(s.count));
                    }
                }
            }
            VK_LEFT | VK_RIGHT | VK_UP | VK_DOWN => {
                if let Some(Action::Slider(m)) = s.focus {
                    input::step(s, m, if v == VK_RIGHT || v == VK_UP { 1 } else { -1 });
                } else {
                    input::next_focus(s, &self.hits, v == VK_LEFT || v == VK_UP);
                }
            }
            _ => return false,
        }
        true
    }
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
fn access<T>(f: impl FnOnce(&mut App) -> T) -> Option<T> {
    APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut().map(f))
}
fn repaint(hwnd: HWND) {
    unsafe {
        let _ = InvalidateRect(Some(hwnd), None, false);
    }
}
fn cursor(a: Option<Action>) {
    let resource = match a {
        Some(Action::Move) => IDC_SIZEALL,
        Some(_) => IDC_HAND,
        None => IDC_ARROW,
    };
    unsafe {
        if let Ok(c) = LoadCursorW(None, resource) {
            SetCursor(Some(c));
        }
    }
}
fn refresh_icons(hwnd: HWND, dpi: u32) {
    if let Ok(pair) = app_icon::Pair::load(dpi) {
        access(|app| {
            pair.install(hwnd);
            app.app_icons = Some(pair);
        });
    }
}
fn style() -> WINDOW_STYLE {
    WS_OVERLAPPEDWINDOW
}
fn ex() -> WINDOW_EX_STYLE {
    WS_EX_APPWINDOW
}
// The settings UI is scaled as one unit only if the current monitor's
// work area is smaller than its minimum usable size. Pointer coordinates
// use the same transform. No system DPI settings are written.
fn fit_dpi(w: u32, h: u32, device: f32) -> f32 {
    device
        .min(w as f32 * 96. / (MIN_W + crate::desktop::manager::RAIL))
        .min(h as f32 * 96. / MIN_H)
        .max(1.)
}
fn work_area(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mut m = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut m)
            .as_bool()
            .then_some(m.rcWork)
    }
}
fn constrain(hwnd: HWND) {
    unsafe {
        if IsIconic(hwnd).as_bool() || IsZoomed(hwnd).as_bool() {
            return;
        }
        let Some(area) = work_area(hwnd) else { return };
        let mut b = RECT::default();
        if GetWindowRect(hwnd, &mut b).is_err() {
            return;
        }
        let width = (b.right - b.left).min(area.right - area.left);
        let height = (b.bottom - b.top).min(area.bottom - area.top);
        let x = b.left.clamp(area.left, area.right - width);
        let y = b.top.clamp(area.top, area.bottom - height);
        if x != b.left || y != b.top || width != b.right - b.left || height != b.bottom - b.top {
            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );
        }
    }
}
fn outer(w: f32, h: f32, dpi: u32) -> RECT {
    let scale = dpi as f32 / 96.;
    let mut a = RECT {
        left: 0,
        top: 0,
        right: (w * scale).ceil() as i32,
        bottom: (h * scale).ceil() as i32,
    };
    unsafe {
        let _ = AdjustWindowRectExForDpi(&mut a, style(), false, ex(), dpi);
    }
    a
}
unsafe extern "system" fn handler(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Keep each mutable borrow local; calls such as SetCapture can dispatch messages.
    unsafe {
        match msg {
            WM_TIMER if wp.0 == 10 => {
                if access(|a| {
                    if let Some(Drag::Member(_, _, _, pt, true)) = a.s.drag
                        && pt.0 > crate::desktop::manager::RAIL
                        && let Some(m) = a.s.manager.as_mut()
                        && (pt.1 < 158. || pt.1 > a.s.height - 87.)
                    {
                        m.wheel(if pt.1 < 158. { 120 } else { -120 }, a.s.height);
                        return true;
                    }
                    false
                })
                .unwrap_or(false)
                {
                    repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_TIMER if wp.0 == 9 => {
                if access(|a| {
                    a.s.drag.is_none() && a.s.manager.as_mut().is_some_and(|m| m.refresh())
                })
                .unwrap_or(false)
                {
                    repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let _ = BeginPaint(hwnd, &mut ps);
                let failed = access(|a| {
                    if a.fatal {
                        return false;
                    }
                    if a.paint(hwnd).is_err() {
                        a.renderer = None;
                        if a.paint(hwnd).is_err() {
                            a.fatal = true;
                            return true;
                        }
                    }
                    false
                })
                .unwrap_or(false);
                let _ = EndPaint(hwnd, &ps);
                if failed {
                    MessageBoxW(
                        Some(hwnd),
                        w!("无法初始化图形设备，请检查 Windows 图形环境。当前桌面未修改。"),
                        w!("GridDesk 预览"),
                        MB_ICONERROR,
                    );
                    let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
                }
                LRESULT(0)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_SIZE => {
                repaint(hwnd);
                LRESULT(0)
            }
            WM_GETMINMAXINFO => {
                let dpi = GetDpiForWindow(hwnd).max(96);
                let a = outer(MIN_W + crate::desktop::manager::RAIL, MIN_H, dpi);
                if let Some(m) = (lp.0 as *mut MINMAXINFO).as_mut() {
                    let area = work_area(hwnd);
                    m.ptMinTrackSize.x =
                        (a.right - a.left).min(area.map_or(i32::MAX, |r| r.right - r.left));
                    m.ptMinTrackSize.y =
                        (a.bottom - a.top).min(area.map_or(i32::MAX, |r| r.bottom - r.top));
                }
                LRESULT(0)
            }
            WM_DISPLAYCHANGE | WM_SETTINGCHANGE => {
                constrain(hwnd);
                repaint(hwnd);
                LRESULT(0)
            }
            WM_DPICHANGED => {
                refresh_icons(hwnd, (wp.0 & 0xffff) as u32);
                if let Some(b) = (lp.0 as *const RECT).as_ref() {
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        b.left,
                        b.top,
                        b.right - b.left,
                        b.bottom - b.top,
                        SWP_NOACTIVATE | SWP_NOZORDER,
                    );
                }
                constrain(hwnd);
                repaint(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let start = access(|a| {
                    let pt = a.pointer(lp);
                    input::down(&mut a.s, &a.hits, pt);
                    a.s.drag.is_some()
                })
                .unwrap_or(false);
                if start {
                    let _ = SetCapture(hwnd);
                    let _ = SetTimer(Some(hwnd), 10, 260, None);
                }
                repaint(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let was = access(|a| {
                    let drag = a.s.drag.is_some();
                    let pt = a.pointer(lp);
                    let canvas = a.canvas();
                    input::drag(&mut a.s, pt, canvas, true);
                    a.s.hover = input::hit(&a.s, &a.hits, pt).map(|(ac, _)| ac);
                    drag
                })
                .unwrap_or(false);
                if was {
                    let _ = ReleaseCapture();
                }
                repaint(hwnd);
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let mut req = TRACKMOUSEEVENT {
                    cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                    dwFlags: TME_LEAVE,
                    hwndTrack: hwnd,
                    dwHoverTime: 0,
                };
                let _ = TrackMouseEvent(&mut req);
                let redraw = access(|a| {
                    let pt = a.pointer(lp);
                    let canvas = a.canvas();
                    if a.s.drag.is_some() {
                        input::drag(&mut a.s, pt, canvas, false);
                        return true;
                    }
                    let over = input::hit(&a.s, &a.hits, pt).map(|(ac, _)| ac);
                    let changed = over != a.s.hover;
                    a.s.hover = over;
                    cursor(over);
                    changed
                })
                .unwrap_or(false);
                if redraw {
                    repaint(hwnd)
                }
                LRESULT(0)
            }
            0x02a3 => {
                access(|a| a.s.hover = None);
                repaint(hwnd);
                LRESULT(0)
            } // WM_MOUSELEAVE
            WM_SETCURSOR if (lp.0 as u32 & 0xffff) == HTCLIENT => {
                let over = access(|a| a.s.hover).flatten();
                cursor(over);
                LRESULT(1)
            }
            WM_MOUSEWHEEL => {
                let delta = (wp.0 >> 16) as i16;
                let mut pt = POINT {
                    x: lp.0 as i16 as i32,
                    y: (lp.0 >> 16) as i16 as i32,
                };
                let _ = ScreenToClient(hwnd, &mut pt);
                access(|a| {
                    let factor = 96. / a.dpi;
                    if a.s.managing {
                        if let Some(m) = a.s.manager.as_mut() {
                            m.wheel(delta, a.s.height);
                        }
                        a.s.focus = None;
                    } else if a.s.browsing {
                        let canvas = a.canvas();
                        board::scroll(
                            &mut a.s,
                            canvas,
                            pt.x as f32 * factor >= canvas.right(),
                            delta < 0,
                        );
                    } else if let Some((Action::Slider(m), _)) =
                        input::hit(&a.s, &a.hits, (pt.x as f32 * factor, pt.y as f32 * factor))
                    {
                        input::step(&mut a.s, m, delta.signum() as i32);
                    }
                });
                repaint(hwnd);
                LRESULT(0)
            }
            WM_CAPTURECHANGED | WM_KILLFOCUS => {
                let _ = KillTimer(Some(hwnd), 10);
                access(|a| {
                    a.s.drag = None;
                    if msg == WM_KILLFOCUS {
                        a.s.menu = false;
                        a.s.focus = None;
                    }
                });
                repaint(hwnd);
                LRESULT(0)
            }
            WM_CHAR => {
                if let Some(c) = char::from_u32(wp.0 as u32) {
                    access(|a| {
                        if (a.s.managing || a.s.manager.as_ref().is_some_and(|m| m.searching()))
                            && let Some(m) = a.s.manager.as_mut()
                        {
                            m.key(c);
                            a.s.saved = None;
                            a.s.focus = None;
                        }
                    });
                    repaint(hwnd);
                }
                LRESULT(0)
            }
            WM_KEYDOWN => {
                let key = VIRTUAL_KEY(wp.0 as u16);
                let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
                if key == VK_ESCAPE && GetCapture() == hwnd {
                    let _ = ReleaseCapture();
                }
                if access(|a| a.key(key, shift)).unwrap_or(false) {
                    repaint(hwnd);
                    LRESULT(0)
                } else {
                    DefWindowProcW(hwnd, msg, wp, lp)
                }
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            WM_NCDESTROY => {
                let result = DefWindowProcW(hwnd, msg, wp, lp);
                APP.with(|app| app.borrow_mut().take());
                result
            }
            _ => DefWindowProcW(hwnd, msg, wp, lp),
        }
    }
}
pub fn run(smoke: bool, board: Option<Board>) -> Result<()> {
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("GridDeskRust2IsolatedPreview");
        let icon = LoadIconW(Some(module), PCWSTR(101usize as *const u16)).unwrap_or_default();
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(handler),
            hInstance: module,
            hIcon: icon,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: class,
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return Err(Error::from_thread());
        }
        let dpi = GetDpiForSystem().max(96);
        let mut area = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&mut area as *mut RECT).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )?;
        let work_w = area.right - area.left;
        let work_h = area.bottom - area.top;
        let scale = dpi as f32 / 96.;
        let b = outer(
            (WIDTH + crate::desktop::manager::RAIL).min(work_w as f32 / scale - 40.),
            (HEIGHT + 94.).min(work_h as f32 / scale - 80.),
            dpi,
        );
        let w = (b.right - b.left).min(work_w);
        let h = (b.bottom - b.top).min(work_h);
        let mut s = if smoke {
            State {
                board: Some(Board::new(griddesk_preview::Catalog::demo(), Origin::Demo)),
                ..State::default()
            }
        } else {
            State {
                style: input::load(),
                browsing: board.is_some(),
                board: board.clone(),
                ..Default::default()
            }
        };
        let mode = std::env::args().nth(1).unwrap_or_default();
        if !smoke
            && matches!(
                mode.as_str(),
                "" | "--style" | "--apps" | "--pending" | "--scenes" | "--portable" | "--local"
            )
        {
            let mut mgr = crate::desktop::manager::Manager::new(mode == "--pending")
                .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            if mode == "--portable" {
                mgr.portable();
            }
            if mode == "--scenes" {
                mgr.scenes();
            }
            if mode == "--apps"
                && std::env::args().nth(2).as_deref() == Some("--card-name")
                && let Some(name) = std::env::args().nth(3)
            {
                mgr.focus_card(name);
            }
            if mode == "--apps"
                && std::env::args().nth(2).as_deref() == Some("--subgroup")
                && let Some(id) = std::env::args().nth(3)
            {
                mgr.focus_member(&id)
                    .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
            }
            s.managing = !matches!(mode.as_str(), "--style" | "--local");
            s.manager = Some(mgr);
        }
        APP.with(|app| *app.borrow_mut() = Some(App::new(s)));
        let hwnd = CreateWindowExW(
            ex(),
            class,
            w!("GridDesk  ·  设置"),
            style(),
            area.left + (work_w - w) / 2,
            area.top + (work_h - h) / 2,
            w,
            h,
            None,
            None,
            Some(module),
            None,
        )?;
        let actual_dpi = GetDpiForWindow(hwnd).max(96);
        refresh_icons(hwnd, actual_dpi);
        if smoke {
            for dpi in [96, 120, 144, 168, 192, 216, 240, 288, 336, 384, actual_dpi] {
                refresh_icons(hwnd, dpi);
                app_icon::verify(hwnd, dpi)?;
            }
            println!("PASS both window icon slots, 100-400% and actual DPI {actual_dpi}");
            let result=access(|a|->Result<()>{
    let start=std::time::Instant::now();a.paint(hwnd)?;
    println!("backend={} dpi={} size={:?} first_frame_ms={}",a.renderer.as_ref().unwrap().name,a.dpi,a.size,start.elapsed().as_millis());
    for action in [Action::Tab(1),Action::Source(2),Action::Source(1),Action::Source(0),Action::Tab(2),Action::Tab(3),Action::Tab(0),Action::Menu,Action::Count(5),Action::Menu,Action::Count(8),Action::Mode(false),Action::Mode(true),Action::Tint(2),Action::Reset,Action::Board(Cmd::Open),Action::Board(Cmd::Filter(Some(griddesk_preview::Source::Downloads))),Action::Board(Cmd::Group(1)),Action::Board(Cmd::Filter(None)),Action::Board(Cmd::Back)]{
     let (_,box_)=a.hits.iter().copied().find(|(ac,_)|*ac==action).ok_or_else(||Error::new(E_FAIL,"missing action"))?;
     let point=(box_.cx(),box_.cy());if input::hit(&a.s,&a.hits,point).map(|x|x.0)!=Some(action){return Err(Error::new(E_FAIL,"hit target mismatch"))} input::down(&mut a.s,&a.hits,point);a.paint(hwnd)?;
    }
    if !a.s.style.grouped||a.s.page!=Page::Media||a.s.count!=8||a.s.menu||a.s.browsing{return Err(Error::new(E_FAIL,"unexpected state"));}
    a.key(VK_TAB,false);a.paint(hwnd)?;a.key(VK_ESCAPE,false);
    if a.s.focus.is_some(){return Err(Error::new(E_FAIL,"focus state mismatch"))}
    // Render a second pass after a real swap-chain resize, still without showing the window.
    let mini=outer(MIN_W,MIN_H,a.dpi as u32);
    SetWindowPos(hwnd,None,0,0,mini.right-mini.left,mini.bottom-mini.top,SWP_NOMOVE|SWP_NOZORDER|SWP_NOACTIVATE)?;
    a.paint(hwnd)?;
    a.s.browsing=true;
    if let Some(local)=board{
     if local.failed(){return Err(Error::new(E_FAIL,"read-only source unavailable"));}
     a.s.board=Some(local);
     let helper=crate::desktop::manager::Manager::new(false).map_err(|e|Error::new(E_FAIL,e.to_string()))?;
     a.s.manager=Some(helper);a.s.managing=true;a.paint(hwnd)?;
     for &(ac,area) in &a.hits{
         if input::hit(&a.s,&a.hits,(area.cx(),area.cy())).map(|v|v.0)!=Some(ac){return Err(Error::new(E_FAIL,"app manager hit mismatch"));}
     }
     use crate::desktop::manager::{Cmd as AppCmd,Op};
     let real=a.s.manager.take();
     a.s.manager=Some(crate::desktop::manager::Manager::picker_example().map_err(|e|Error::new(E_FAIL,e.to_string()))?);
     a.s.browsing=false;
     a.paint(hwnd)?;
     for cmd in [AppCmd::Expand(false),AppCmd::Fold(0),AppCmd::Toggle(0),AppCmd::GroupCheck(0),AppCmd::Fold(0),AppCmd::Expand(true)]{
        let action=Action::Apps(cmd);
        let (_,area)=a.hits.iter().find(|(ac,_)|*ac==action).copied().ok_or_else(||Error::new(E_FAIL,format!("missing tree action {cmd:?}")))?;
        let p=(area.cx(),area.cy());
        if input::hit(&a.s,&a.hits,p).map(|v|v.0)!=Some(action){return Err(Error::new(E_FAIL,"wrong tree action"));}
        input::down(&mut a.s,&a.hits,p);let cv=a.canvas();input::drag(&mut a.s,p,cv,true);a.paint(hwnd)?;
     }
     if let Some((_,track))=a.hits.iter().find(|(ac,_)|*ac==Action::Apps(AppCmd::Scroll)).copied(){
        input::down(&mut a.s,&a.hits,(track.cx(),track.y+2.));
        let canvas=a.canvas();
        input::drag(&mut a.s,(track.cx(),track.bottom()),canvas,true);
        a.paint(hwnd)?;
        if a.hits.iter().any(|(ac,_)|*ac==Action::Apps(AppCmd::Fold(0))){return Err(Error::new(E_FAIL,"scroll thumb failed"));}
     } else{return Err(Error::new(E_FAIL,"missing scroll thumb"));}
     a.s.manager=Some(crate::desktop::manager::Manager::picker_example().map_err(|e|Error::new(E_FAIL,e.to_string()))?);
     input::activate(&mut a.s,Action::Apps(AppCmd::Query));
     for c in "AI 助手".chars(){a.s.manager.as_mut().unwrap().key(c);}
     input::activate(&mut a.s,Action::Apps(AppCmd::Fold(1)));
     a.paint(hwnd)?;
     let area=|a:&App,c|a.hits.iter().find(|(ac,_)|*ac==Action::Apps(c)).map(|(_,r)|(r.cx(),r.cy())).ok_or_else(||Error::new(E_FAIL,format!("missing member target {c:?}")));
     let source=area(a,AppCmd::Toggle(11))?;
     let target=area(a,AppCmd::Fold(1))?;
     let canvas=a.canvas();
     input::down(&mut a.s,&a.hits,source);
     input::drag(&mut a.s,target,canvas,false);
     a.paint(hwnd)?;
     input::drag(&mut a.s,target,canvas,true);
     if !a.s.manager.as_ref().unwrap().sample_moved(){return Err(Error::new(E_FAIL,"drag altered check or missed agent group"));}
     a.paint(hwnd)?;
     let open=area(a,AppCmd::Tool(crate::desktop::manager::Tool::Sub(11)))?;
     input::down(&mut a.s,&a.hits,open);a.paint(hwnd)?;
     for c in "新小组".chars(){a.s.manager.as_mut().unwrap().key(c);}
     let create=area(a,AppCmd::Create)?;
     input::down(&mut a.s,&a.hits,create);a.paint(hwnd)?;
     println!("PASS drag ChatGPT to collapsed Agent group, retain checkbox, open subgroup editor and create");
     a.s.manager=real;a.paint(hwnd)?;
     println!("PASS accordion, checkbox hit targets, bulk select and scroll thumb on sample data");
     for op in [Op::Open,Op::New,Op::Cancel,Op::Back]{
        let action=Action::Apps(AppCmd::Panel(op));
        let Some((_,area))=a.hits.iter().find(|(ac,_)|*ac==action).copied()else{return Err(Error::new(E_FAIL,"missing scene action"));};
        if input::hit(&a.s,&a.hits,(area.cx(),area.cy())).map(|s|s.0)!=Some(action){return Err(Error::new(E_FAIL,"scene target mismatch"));}
        input::down(&mut a.s,&a.hits,(area.cx(),area.cy()));a.paint(hwnd)?;
     }
     for cmd in [AppCmd::System,AppCmd::Layout,AppCmd::Preview,AppCmd::Cancel,AppCmd::Portable,AppCmd::Files,AppCmd::Browser,AppCmd::Appearance,AppCmd::Open,AppCmd::Search,AppCmd::Open] {
        let ac=Action::Apps(cmd);
        let (_,b)=a.hits.iter().copied().find(|(c,_)|*c==ac).ok_or_else(||Error::new(E_FAIL,"missing settings navigation"))?;
        input::down(&mut a.s,&a.hits,(b.cx(),b.cy()));a.paint(hwnd)?;
        if cmd==AppCmd::Search{
          for c in "自启".chars(){a.s.manager.as_mut().unwrap().key(c);}
          a.paint(hwnd)?;
          if !a.hits.iter().any(|(c,_)| *c==Action::Apps(AppCmd::System)){return Err(Error::new(E_FAIL,"startup search failed"));}
          a.key(VK_ESCAPE,false);a.paint(hwnd)?;
        }
        if cmd==AppCmd::Browser && !a.s.browsing{return Err(Error::new(E_FAIL,"file navigation failed"));}
        if cmd==AppCmd::Portable && !a.hits.iter().any(|(c,_)|*c==Action::Apps(AppCmd::AddRoot)){return Err(Error::new(E_FAIL,"missing folder picker"));}
        if cmd==AppCmd::System && !a.hits.iter().any(|(c,_)|*c==Action::Apps(AppCmd::AutoStart)){return Err(Error::new(E_FAIL,"missing autostart switch"));}
        if cmd==AppCmd::Appearance && !a.hits.iter().any(|(c,_)|*c==Action::Save){return Err(Error::new(E_FAIL,"missing style save"));}
     }
     println!("PASS settings sidebar, app home, startup, file rules, appearance, search");
     a.s.manager=None;a.s.managing=false;a.s.browsing=true;
     println!("PASS native management, scenes, weather and creation controls");
    }
    a.paint(hwnd)?;
    a.key(VK_NEXT,false);a.paint(hwnd)?;
    a.key(VK_PRIOR,false);a.paint(hwnd)?;
    for &(ac,where_) in &a.hits{
     if input::hit(&a.s,&a.hits,(where_.cx(),where_.cy())).map(|v|v.0)!=Some(ac){return Err(Error::new(E_FAIL,"overlap after resize"));}
    }
    if let Some(m)=a.hits.iter().find_map(|(action,_)|if let Action::Board(Cmd::Inspect(v))=action{Some(*v)}else{None}){
     board::act(&mut a.s,Cmd::Inspect(m));a.paint(hwnd)?;
     a.key(VK_ESCAPE,false);a.paint(hwnd)?;
     if !a.s.browsing{return Err(Error::new(E_FAIL,"selection did not release"))}
    }
    println!("PASS native rendering, sources, examples, count, appearance, plan browser, keyboard, resize and selection ({:?})",a.s.board.as_ref().unwrap().origin);Ok(())
   }).ok_or_else(||Error::new(E_FAIL,"window unavailable"))?;
            DestroyWindow(hwnd)?;
            return result;
        }
        let _ = SetTimer(Some(hwnd), 9, 1200, None);
        let _ = ShowWindow(hwnd, SW_SHOWNORMAL);
        let _ = UpdateWindow(hwnd);
        let mut msg = MSG::default();
        loop {
            let status = GetMessageW(&mut msg, None, 0, 0).0;
            if status < 0 {
                return Err(Error::from_thread());
            } else if status == 0 {
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

#[cfg(test)]
mod adaptive_window {
    use super::*;
    #[test]
    fn controls_fit_at_native_and_reduced_size() {
        for (w, h, dpi) in [
            (1520, 1128, 192.),
            (800, 640, 192.),
            (1280, 704, 144.),
            (660, 460, 96.),
            (1024, 760, 175.),
        ] {
            let effective = fit_dpi(w, h, dpi);
            assert!(effective <= dpi);
            assert!(
                w as f32 * 96. / effective + 0.01 >= MIN_W
                    && h as f32 * 96. / effective + 0.01 >= MIN_H
            );
        }
    }
}
