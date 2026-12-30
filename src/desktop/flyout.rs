use super::{DResult, paint, screens::Screens, session};
use crate::{graphics, layout::r};
use windows::{
    Win32::{
        Foundation::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
    core::w,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Manage,
    Settings,
    Files,
    Return,
    Pause,
    Reset,
    Refresh,
    Scene(usize),
    Scenes,
    Pending,
    PickScene,
    RefreshSky,
    Previous,
    Next,
    HideGroup,
    Lock,
    Rows(u8),
    Move,
    Open,
    Locate,
    Remove,
    HideItem,
    UndoHide,
    ToggleDownloads,
    ToggleFiles,
    Reclass,
    Subgroup,
    CardPrefs,
}
pub struct Entry(pub Command, pub String);
pub fn choice(action: Command, label: &str) -> Entry {
    Entry(action, label.to_string())
}
fn draw(h: HWND, b: RECT, scale: f32, options: &[Entry], hover: Option<usize>) -> DResult<()> {
    let w = (b.right - b.left) as u32;
    let height = (b.bottom - b.top) as u32;
    let pixels = graphics::offscreen(w, height, 96. * scale, |p| {
        let panel = r(0., 0., w as f32 / scale, height as f32 / scale).pad(4.);
        p.shadow(panel, 11., 0.24);
        p.fill(panel, 11., 0xfafcff, 0.998);
        p.stroke(panel.pad(0.5), 11., 0xd8e2ef, 1., 1.);
        for (j, Entry(action, label)) in options.iter().enumerate() {
            let a = r(9., 9. + j as f32 * 32., panel.w - 10., 31.);
            let color = if *action == Command::Remove {
                0xb33846
            } else {
                0x193852
            };
            if hover == Some(j) {
                p.fill(
                    a,
                    7.,
                    if *action == Command::Remove {
                        0xffe7eb
                    } else {
                        0xe3efff
                    },
                    1.,
                );
            }
            if matches!(action, Command::Scene(_)) {
                let on = label.starts_with('✓');
                if on {
                    p.fill(a, 7., 0x2464d8, 0.08);
                    p.polyline(
                        &[
                            (a.x + 11., a.cy()),
                            (a.x + 15., a.cy() + 4.),
                            (a.x + 23., a.cy() - 4.),
                        ],
                        0x2565c6,
                        1.8,
                    );
                }
                p.text(
                    label.trim_start_matches('✓').trim(),
                    r(a.x + 32., a.y, a.w - 40., a.h),
                    13.,
                    if on { 0x1e5ebc } else { color },
                    on,
                    false,
                );
            } else {
                p.text(
                    label,
                    r(a.x + 13., a.y, a.w - 22., a.h),
                    12.5,
                    color,
                    false,
                    false,
                );
            }
        }
        Ok(())
    })?;
    paint::update(h, b, &pixels)
}
struct Cleanup(HWND);
impl Drop for Cleanup {
    fn drop(&mut self) {
        unsafe {
            if GetCapture() == self.0 {
                let _ = ReleaseCapture();
            }
            let _ = DestroyWindow(self.0);
        }
    }
}
pub fn pick(map: &Screens, pt: POINT, options: &[Entry]) -> DResult<Option<Command>> {
    let mi = map.containing(pt.x, pt.y);
    let m = map.list[mi];
    let (x, y) = m.dip(pt.x, pt.y);
    let w = if options
        .iter()
        .any(|e| matches!(e.0, Command::Scene(_)) && e.1.chars().count() > 13)
    {
        293.
    } else {
        207.
    };
    let height = 18. + options.len() as f32 * 32.;
    let b = m.native(r(
        x.min(m.w - w - 2.).max(0.),
        y.min(m.h - height - 2.).max(0.),
        w,
        height,
    ));
    unsafe {
        let h = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_LAYERED,
            w!("GridDesk.Rust.Desktop.2.Pane"),
            None,
            WS_POPUP,
            b.left,
            b.top,
            b.right - b.left,
            b.bottom - b.top,
            None,
            None,
            Some(GetModuleHandleW(None)?.into()),
            None,
        )?;
        let _cleanup = Cleanup(h);
        draw(h, b, m.scale, options, None)?;
        let _ = ShowWindow(h, SW_SHOW);
        let _ = SetForegroundWindow(h);
        let _ = SetCapture(h);
        let mut selected = None;
        let mut pressed = false;
        loop {
            let mut msg = MSG::default();
            let status = GetMessageW(&mut msg, None, 0, 0).0;
            if status <= 0 {
                if status == 0 {
                    PostQuitMessage(0)
                }
                break;
            }
            if matches!(
                msg.message,
                session::MSG_RESTORE | session::MSG_REFRESH | session::MSG_SETTINGS | WM_QUIT
            ) {
                let _ = PostMessageW(Some(msg.hwnd), msg.message, msg.wParam, msg.lParam);
                break;
            }
            if GetCapture() != h {
                break;
            }
            let mut new = selected;
            match msg.message {
                WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_RBUTTONDOWN => {
                    let tx = (msg.pt.x - b.left) as f32 / m.scale;
                    let ty = (msg.pt.y - b.top) as f32 / m.scale;
                    new = if tx >= 8. && tx < w - 8. && ty >= 9. && ty < height - 9. {
                        Some(((ty - 9.) / 32.) as usize)
                    } else {
                        None
                    };
                    if msg.message == WM_RBUTTONDOWN
                        || msg.message == WM_LBUTTONDOWN && new.is_none()
                    {
                        break;
                    }
                    if msg.message == WM_LBUTTONDOWN {
                        pressed = true;
                    }
                    if msg.message == WM_LBUTTONUP && pressed {
                        return Ok(new.and_then(|k| options.get(k)).map(|e| e.0));
                    }
                }
                WM_KEYDOWN => match VIRTUAL_KEY(msg.wParam.0 as u16) {
                    VK_ESCAPE => break,
                    VK_DOWN | VK_TAB => new = Some(selected.map_or(0, |v| (v + 1) % options.len())),
                    VK_UP => {
                        new = Some(selected.map_or(options.len() - 1, |v| {
                            (v + options.len() - 1) % options.len()
                        }))
                    }
                    VK_RETURN | VK_SPACE => {
                        return Ok(selected.and_then(|v: usize| options.get(v)).map(|e| e.0));
                    }
                    _ => {}
                },
                WM_TIMER if GetForegroundWindow() != h => break,
                _ => {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
            if selected != new {
                selected = new;
                draw(h, b, m.scale, options, selected)?;
            }
        }
    }
    Ok(None)
}
