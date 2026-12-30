//! Keep a separate native icon for each of the two Win32 window slots.
//! These are private LoadImage handles. The class fallback is shared and
//! is never destroyed here.
use std::mem::size_of;
use windows::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::{BITMAP, DeleteObject, GetObjectW},
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::GetSystemMetricsForDpi, WindowsAndMessaging::*},
    },
    core::{Error, PCWSTR, Result},
};
const RESOURCE: PCWSTR = PCWSTR(101usize as *const u16);

struct Owned(HICON);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

pub struct Pair {
    large: Owned,
    small: Owned,
}
fn dimensions(dpi: u32, small: bool) -> (i32, i32) {
    let (x, y) = if small {
        (SM_CXSMICON, SM_CYSMICON)
    } else {
        (SM_CXICON, SM_CYICON)
    };
    unsafe {
        (
            GetSystemMetricsForDpi(x, dpi),
            GetSystemMetricsForDpi(y, dpi),
        )
    }
}
impl Pair {
    pub fn load(dpi: u32) -> Result<Self> {
        let module: HINSTANCE = unsafe { GetModuleHandleW(None)? }.into();
        let read = |small: bool| -> Result<Owned> {
            let (w, h) = dimensions(dpi, small);
            let icon =
                unsafe { LoadImageW(Some(module), RESOURCE, IMAGE_ICON, w, h, LR_DEFAULTCOLOR)? };
            Ok(Owned(HICON(icon.0)))
        };
        Ok(Self {
            large: read(false)?,
            small: read(true)?,
        })
    }
    /// The caller keeps this pair alive until both slots have been updated.
    pub fn install(&self, hwnd: HWND) {
        for (slot, icon) in [(ICON_BIG, &self.large), (ICON_SMALL, &self.small)] {
            let raw = icon.0;
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(slot as usize)),
                    Some(LPARAM(raw.0 as isize)),
                );
            }
        }
    }
}

fn measure(icon: HICON) -> Result<(i32, i32)> {
    let mut info = ICONINFO::default();
    let mut bm = BITMAP::default();
    unsafe {
        GetIconInfo(icon, &mut info)?;
        let bytes = GetObjectW(
            info.hbmColor.into(),
            size_of::<BITMAP>() as i32,
            Some((&mut bm as *mut BITMAP).cast()),
        );
        for b in [info.hbmColor, info.hbmMask] {
            if !b.is_invalid() {
                let _ = DeleteObject(b.into());
            }
        }
        if bytes == 0 {
            return Err(Error::new(E_FAIL, "Cannot inspect app icon"));
        }
    }
    Ok((bm.bmWidth, bm.bmHeight))
}
/// Query the actual window handles. Used only by the invisible test window.
pub fn verify(hwnd: HWND, dpi: u32) -> Result<()> {
    for slot in [ICON_BIG, ICON_SMALL] {
        let result = unsafe {
            SendMessageW(
                hwnd,
                WM_GETICON,
                Some(WPARAM(slot as usize)),
                Some(LPARAM(dpi as isize)),
            )
        };
        let handle = HICON(result.0 as *mut _);
        if handle.is_invalid() || measure(handle)? != dimensions(dpi, slot == ICON_SMALL) {
            return Err(Error::new(E_FAIL, "Unexpected window icon size"));
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn windows_frame_sizes() {
        for (dpi, small) in [
            (96, 16),
            (120, 20),
            (144, 24),
            (168, 28),
            (192, 32),
            (216, 36),
            (240, 40),
            (288, 48),
            (336, 56),
            (384, 64),
        ] {
            assert_eq!(dimensions(dpi, true), (small, small));
            assert_eq!(dimensions(dpi, false), (small * 2, small * 2));
        }
    }
    #[test]
    fn embedded_directory() {
        let bytes = include_bytes!("../GridDesk.ico");
        assert_eq!(bytes[..4], [0, 0, 1, 0]);
        let u16le =
            |ofs: usize| u16::from_le_bytes(bytes[ofs..ofs + 2].try_into().unwrap()) as usize;
        let u32le =
            |ofs: usize| u32::from_le_bytes(bytes[ofs..ofs + 4].try_into().unwrap()) as usize;
        let n = u16le(4);
        let mut sides = Vec::new();
        let mut next = 6 + n * 16;
        for i in 0..n {
            let h = 6 + i * 16;
            assert_eq!(bytes[h], bytes[h + 1]);
            let w = if bytes[h] == 0 {
                256
            } else {
                usize::from(bytes[h])
            };
            sides.push(w);
            assert_eq!(u16le(h + 4), 1);
            assert_eq!(u16le(h + 6), 32);
            let len = u32le(h + 8);
            let start = u32le(h + 12);
            assert_eq!(start, next);
            next += len;
            let data = &bytes[start..next];
            let reader = png::Decoder::new(data).read_info().unwrap();
            let meta = reader.info();
            assert_eq!((meta.width as usize, meta.height as usize), (w, w));
            assert_eq!(meta.color_type, png::ColorType::Rgba);
        }
        assert_eq!(bytes.len(), next);
        for w in [
            16, 20, 24, 28, 32, 36, 40, 44, 48, 56, 64, 72, 80, 96, 112, 128, 256,
        ] {
            assert!(sides.contains(&w));
        }
    }
}
