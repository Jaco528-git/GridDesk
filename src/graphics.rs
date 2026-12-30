//! Production draw calls go to DirectComposition. Standalone image tests use WIC.
use crate::layout::Rect;
use std::{cell::RefCell, collections::HashMap};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D::*,
            Direct3D11::*,
            DirectComposition::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
            Imaging::*,
        },
        System::Com::*,
    },
    core::{Interface, Result, w},
};
use windows_numerics::{Matrix3x2, Vector2};

pub fn point(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}
fn rect(a: Rect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: a.x,
        top: a.y,
        right: a.right(),
        bottom: a.bottom(),
    }
}
fn rounded(a: Rect, radius: f32) -> D2D1_ROUNDED_RECT {
    D2D1_ROUNDED_RECT {
        rect: rect(a),
        radiusX: radius,
        radiusY: radius,
    }
}
fn color(c: u32, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: ((c >> 16) & 255) as f32 / 255.,
        g: ((c >> 8) & 255) as f32 / 255.,
        b: (c & 255) as f32 / 255.,
        a,
    }
}
fn format() -> D2D1_PIXEL_FORMAT {
    D2D1_PIXEL_FORMAT {
        format: DXGI_FORMAT_B8G8R8A8_UNORM,
        alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
    }
}
fn matrix(sx: f32, sy: f32, dx: f32, dy: f32) -> Matrix3x2 {
    Matrix3x2 {
        M11: sx,
        M12: 0.,
        M21: 0.,
        M22: sy,
        M31: dx,
        M32: dy,
    }
}

/// A neutral contrast layer belongs to the blurred backdrop. The user tint
/// is then composited with exactly the opacity requested by the slider.
fn veil(tint: u32, alpha: f32) -> (u32, f32) {
    let luma = (((tint >> 16) & 255) * 3 + ((tint >> 8) & 255) * 6 + (tint & 255)) / 10;
    if luma < 128 {
        (0x020913, 0.60)
    } else {
        (0xffffff, ((0.64 - alpha) * 1.38).clamp(0., 0.54))
    }
}

pub struct Painter {
    origin: std::cell::Cell<f32>,
    rt: ID2D1RenderTarget,
    dw: IDWriteFactory,
    ink: ID2D1SolidColorBrush,
    fonts: RefCell<HashMap<(u32, u8, bool), IDWriteTextFormat>>,
    wallpaper: RefCell<Option<Wall>>,
}
struct Wall {
    mood: usize,
    picture: ID2D1Bitmap,
    blur: ID2D1BitmapBrush,
}
impl Painter {
    pub fn new(rt: ID2D1RenderTarget) -> Result<Self> {
        unsafe {
            let dw: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            let ink = rt.CreateSolidColorBrush(&color(0, 1.), None)?;
            rt.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            Ok(Self {
                origin: std::cell::Cell::new(0.),
                rt,
                dw,
                ink,
                fonts: RefCell::default(),
                wallpaper: RefCell::default(),
            })
        }
    }
    pub fn bitmap(&self, source: &IWICBitmap, b: Rect) -> bool {
        unsafe {
            let Ok(icon) = self.rt.CreateBitmapFromWicBitmap(source, None) else {
                return false;
            };
            let size = icon.GetPixelSize();
            if size.width == 0 || size.height == 0 {
                return false;
            }
            let f = (b.w / size.width as f32).min(b.h / size.height as f32);
            let (w, h) = (f * size.width as f32, f * size.height as f32);
            let adjusted = crate::layout::r(b.cx() - w * 0.5, b.cy() - h * 0.5, w, h);
            self.rt.DrawBitmap(
                &icon,
                Some(&rect(adjusted)),
                1.,
                D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                None,
            );
            true
        }
    }
    pub fn clipped(&self, b: Rect, f: impl FnOnce()) {
        unsafe {
            self.rt
                .PushAxisAlignedClip(&rect(b), D2D1_ANTIALIAS_MODE_ALIASED);
        }
        f();
        unsafe {
            self.rt.PopAxisAlignedClip();
        }
    }
    pub fn begin(&self) {
        unsafe {
            self.rt.BeginDraw();
            self.rt.Clear(Some(&color(0xf9fafc, 1.)))
        }
    }
    pub fn end(&self) -> Result<()> {
        unsafe { self.rt.EndDraw(None, None) }
    }
    fn ink(&self, c: u32, a: f32) -> &ID2D1SolidColorBrush {
        unsafe { self.ink.SetColor(&color(c, a)) };
        &self.ink
    }
    pub fn fill(&self, b: Rect, rad: f32, c: u32, a: f32) {
        unsafe {
            if rad > 0. {
                self.rt
                    .FillRoundedRectangle(&rounded(b, rad), self.ink(c, a))
            } else {
                self.rt.FillRectangle(&rect(b), self.ink(c, a))
            }
        }
    }
    pub fn stroke(&self, b: Rect, rad: f32, c: u32, a: f32, th: f32) {
        unsafe {
            self.rt
                .DrawRoundedRectangle(&rounded(b, rad), self.ink(c, a), th, None)
        }
    }
    pub fn disk(&self, x: f32, y: f32, radius: f32, c: u32, a: f32) {
        unsafe {
            self.rt.FillEllipse(
                &D2D1_ELLIPSE {
                    point: point(x, y),
                    radiusX: radius,
                    radiusY: radius,
                },
                self.ink(c, a),
            )
        }
    }
    pub fn ring(&self, x: f32, y: f32, radius: f32, c: u32, th: f32) {
        unsafe {
            self.rt.DrawEllipse(
                &D2D1_ELLIPSE {
                    point: point(x, y),
                    radiusX: radius,
                    radiusY: radius,
                },
                self.ink(c, 1.),
                th,
                None,
            )
        }
    }
    pub fn line(&self, x: f32, y: f32, u: f32, v: f32, c: u32, th: f32) {
        unsafe {
            self.rt
                .DrawLine(point(x, y), point(u, v), self.ink(c, 1.), th, None)
        }
    }
    pub fn polyline(&self, xy: &[(f32, f32)], c: u32, th: f32) {
        for w in xy.windows(2) {
            self.line(w[0].0, w[0].1, w[1].0, w[1].1, c, th)
        }
        for &(x, y) in xy {
            self.disk(x, y, th / 2., c, 1.);
        }
    }
    pub fn polygon(&self, xy: &[(f32, f32)], c: u32, alpha: f32) {
        if xy.len() < 3 {
            return;
        }
        let make = || -> Result<()> {
            unsafe {
                let path = self.rt.GetFactory()?.CreatePathGeometry()?;
                let sink = path.Open()?;
                sink.BeginFigure(point(xy[0].0, xy[0].1), D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLines(
                    &xy[1..]
                        .iter()
                        .map(|&(x, y)| point(x, y))
                        .collect::<Vec<_>>(),
                );
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                sink.Close()?;
                self.rt.FillGeometry(&path, self.ink(c, alpha), None);
                Ok(())
            }
        };
        let _ = make();
    }
    pub fn shade(&self, b: Rect, radius: f32, c1: u32, c2: u32, alpha: f32) {
        let paint = || -> Result<()> {
            unsafe {
                let stops = self.rt.CreateGradientStopCollection(
                    &[
                        D2D1_GRADIENT_STOP {
                            position: 0.,
                            color: color(c1, alpha),
                        },
                        D2D1_GRADIENT_STOP {
                            position: 1.,
                            color: color(c2, alpha),
                        },
                    ],
                    D2D1_GAMMA_2_2,
                    D2D1_EXTEND_MODE_CLAMP,
                )?;
                let g = self.rt.CreateLinearGradientBrush(
                    &D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
                        startPoint: point(b.x, b.y),
                        endPoint: point(b.x, b.bottom()),
                    },
                    None,
                    &stops,
                )?;
                self.rt.FillRoundedRectangle(&rounded(b, radius), &g);
                Ok(())
            }
        };
        if paint().is_err() {
            self.fill(b, radius, c1, alpha)
        }
    }
    pub fn shadow(&self, b: Rect, radius: f32, amount: f32) {
        for i in (1..=10).rev() {
            let f = i as f32;
            self.fill(
                b.shift(0., 2.5).pad(-f * 0.72),
                radius + f * 0.72,
                0x0b1f39,
                amount * (11. - f) / 55.,
            );
        }
    }
    fn font(&self, size: f32, weight: u8, center: bool) -> Result<IDWriteTextFormat> {
        let id = (size.to_bits(), weight, center);
        let mut fonts = self.fonts.borrow_mut();
        if let Some(fmt) = fonts.get(&id) {
            return Ok(fmt.clone());
        }
        unsafe {
            let fmt = self.dw.CreateTextFormat(
                w!("Microsoft YaHei UI"),
                None,
                match weight {
                    2 => DWRITE_FONT_WEIGHT_BOLD,
                    1 => DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    _ => DWRITE_FONT_WEIGHT_NORMAL,
                },
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!("zh-CN"),
            )?;
            fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            fmt.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            if center {
                fmt.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?
            }
            let ellipsis = self.dw.CreateEllipsisTrimmingSign(&fmt)?;
            fmt.SetTrimming(
                &DWRITE_TRIMMING {
                    granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
                    ..Default::default()
                },
                &ellipsis,
            )?;
            fonts.insert(id, fmt.clone());
            Ok(fmt)
        }
    }
    pub fn text(&self, s: &str, b: Rect, sz: f32, c: u32, bold: bool, center: bool) {
        self.draw_text(s, b, sz, c, u8::from(bold), center);
    }
    pub fn title(&self, s: &str, b: Rect, sz: f32, c: u32) {
        self.draw_text(s, b, sz, c, 2, true);
    }
    fn draw_text(&self, s: &str, b: Rect, sz: f32, c: u32, weight: u8, center: bool) {
        if let Ok(fmt) = self.font(sz, weight, center) {
            unsafe {
                let t: Vec<u16> = s.encode_utf16().collect();
                self.rt.DrawText(
                    &t,
                    &fmt,
                    &rect(b),
                    self.ink(c, 1.),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                    DWRITE_MEASURING_MODE_NATURAL,
                );
            }
        }
    }
    pub fn wrapped(&self, s: &str, b: Rect, size: f32, c: u32, center: bool) {
        let draw = || -> Result<()> {
            unsafe {
                let fmt = self.font(size, 0, center)?;
                let t = s.encode_utf16().collect::<Vec<_>>();
                let lines = self.dw.CreateTextLayout(&t, &fmt, b.w, b.h)?;
                lines.SetWordWrapping(DWRITE_WORD_WRAPPING_WRAP)?;
                let (spacing, baseline) = if size < 10.9 {
                    (12.8, 10.3)
                } else {
                    (15., 11.8)
                };
                lines.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, spacing, baseline)?;
                lines.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
                self.rt.DrawTextLayout(
                    point(b.x, b.y),
                    &lines,
                    self.ink(c, 1.),
                    D2D1_DRAW_TEXT_OPTIONS_CLIP,
                );
                Ok(())
            }
        };
        if draw().is_err() {
            self.text(s, b, size, c, false, center);
        }
    }
    pub fn origin_x(&self, x: f32) {
        self.origin.set(x);
        self.end_icon();
    }
    pub fn start_icon(&self, b: Rect) {
        unsafe {
            self.rt
                .SetTransform(&matrix(b.w / 44., b.h / 44., b.x + self.origin.get(), b.y));
        }
    }
    pub fn end_icon(&self) {
        unsafe {
            self.rt.SetTransform(&matrix(1., 1., self.origin.get(), 0.));
        }
    }
    pub fn wallpaper(&self, area: Rect, mood: usize) -> Result<()> {
        let mut cached = self.wallpaper.borrow_mut();
        let (w, h) = crate::art::DIMENSIONS;
        unsafe {
            if cached.as_ref().is_none_or(|a| a.mood != mood) {
                let (photo, soft) = crate::art::landscape(mood);
                let make = |pixels: &[u8]| {
                    self.rt.CreateBitmap(
                        D2D_SIZE_U {
                            width: w,
                            height: h,
                        },
                        Some(pixels.as_ptr().cast()),
                        w * 4,
                        &D2D1_BITMAP_PROPERTIES {
                            pixelFormat: format(),
                            dpiX: 96.,
                            dpiY: 96.,
                        },
                    )
                };
                let picture = make(&photo)?;
                let blurred = make(&soft)?;
                let blur = self.rt.CreateBitmapBrush(&blurred, None, None)?;
                *cached = Some(Wall {
                    mood,
                    picture,
                    blur,
                });
            }
            if let Some(wall) = cached.as_ref() {
                self.rt.DrawBitmap(
                    &wall.picture,
                    Some(&rect(area)),
                    1.,
                    D2D1_BITMAP_INTERPOLATION_MODE_LINEAR,
                    None,
                );
                wall.blur.SetTransform(&matrix(
                    area.w / w as f32,
                    area.h / h as f32,
                    area.x,
                    area.y,
                ));
            }
        }
        Ok(())
    }
    pub fn glass(&self, b: Rect, radius: f32, tint: u32, alpha: f32) {
        self.shadow(b, radius, 0.16);
        if let Some(w) = self.wallpaper.borrow().as_ref() {
            unsafe { self.rt.FillRoundedRectangle(&rounded(b, radius), &w.blur) }
        }
        let (neutral, strength) = veil(tint, alpha);
        if strength > 0. {
            self.fill(b, radius, neutral, strength);
        }
        self.fill(b, radius, tint, alpha);
        self.stroke(b.pad(0.5), radius, 0xffffff, 0.45, 1.);
    }
}

struct Composition {
    _device: IDCompositionDevice,
    _root: IDCompositionVisual,
    _target: IDCompositionTarget,
    swap: IDXGISwapChain1,
    context: ID2D1DeviceContext,
}
impl Composition {
    fn create(
        f: &ID2D1Factory1,
        hwnd: HWND,
        width: u32,
        height: u32,
        driver: D3D_DRIVER_TYPE,
    ) -> Result<Self> {
        unsafe {
            let mut device = None;
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                None,
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )?;
            let gpu: ID3D11Device = device.ok_or_else(windows::core::Error::from_thread)?;
            let dxgi: IDXGIDevice = gpu.cast()?;
            let factory: IDXGIFactory2 = dxgi.GetAdapter()?.GetParent()?;
            let context = f
                .CreateDevice(&dxgi)?
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
            let desc = DXGI_SWAP_CHAIN_DESC1 {
                Width: width,
                Height: height,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
                ..Default::default()
            };
            let swap = factory.CreateSwapChainForComposition(&gpu, &desc, None)?;
            let d: IDCompositionDevice = DCompositionCreateDevice(&dxgi)?;
            let target = d.CreateTargetForHwnd(hwnd, true)?;
            let root = d.CreateVisual()?;
            root.SetContent(&swap)?;
            target.SetRoot(&root)?;
            d.Commit()?;
            let out = Self {
                _device: d,
                _root: root,
                _target: target,
                context,
                swap,
            };
            out.attach()?;
            Ok(out)
        }
    }
    fn attach(&self) -> Result<()> {
        unsafe {
            let surf: IDXGISurface = self.swap.GetBuffer(0)?;
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: format(),
                dpiX: 96.,
                dpiY: 96.,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            };
            let bitmap = self
                .context
                .CreateBitmapFromDxgiSurface(&surf, Some(&props))?;
            self.context.SetTarget(&bitmap);
            Ok(())
        }
    }
    fn resize(&self, w: u32, h: u32) -> Result<()> {
        unsafe {
            self.context.SetTarget(None);
            self.swap
                .ResizeBuffers(0, w, h, DXGI_FORMAT_UNKNOWN, DXGI_SWAP_CHAIN_FLAG(0))?;
            self.attach()
        }
    }
}
enum Target {
    Composed(Composition),
    Window(ID2D1HwndRenderTarget),
}
pub struct Surface {
    target: Target,
    pub paint: Painter,
    pub name: &'static str,
    dims: (u32, u32),
}
impl Surface {
    pub fn new(hwnd: HWND, w: u32, h: u32, dpi: f32) -> Result<Self> {
        unsafe {
            let f: ID2D1Factory1 = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            for (driver, name) in [
                (D3D_DRIVER_TYPE_HARDWARE, "DirectComposition / D3D11"),
                (D3D_DRIVER_TYPE_WARP, "DirectComposition / WARP"),
            ] {
                if let Ok(comp) = Composition::create(&f, hwnd, w, h, driver) {
                    let paint = Painter::new(comp.context.cast()?)?;
                    paint.rt.SetDpi(dpi, dpi);
                    return Ok(Self {
                        target: Target::Composed(comp),
                        paint,
                        name,
                        dims: (w, h),
                    });
                }
            }
            let rt = f.CreateHwndRenderTarget(
                &D2D1_RENDER_TARGET_PROPERTIES::default(),
                &D2D1_HWND_RENDER_TARGET_PROPERTIES {
                    hwnd,
                    pixelSize: D2D_SIZE_U {
                        width: w,
                        height: h,
                    },
                    ..Default::default()
                },
            )?;
            let paint = Painter::new(rt.cast()?)?;
            paint.rt.SetDpi(dpi, dpi);
            Ok(Self {
                target: Target::Window(rt),
                paint,
                name: "Direct2D / HWND",
                dims: (w, h),
            })
        }
    }
    pub fn resize(&mut self, w: u32, h: u32, dpi: f32) -> Result<()> {
        unsafe {
            if self.dims != (w, h) {
                match &self.target {
                    Target::Composed(c) => c.resize(w, h)?,
                    Target::Window(t) => t.Resize(&D2D_SIZE_U {
                        width: w,
                        height: h,
                    })?,
                }
                self.dims = (w, h);
            }
            self.paint.rt.SetDpi(dpi, dpi);
            Ok(())
        }
    }
    pub fn present(&self) -> Result<()> {
        if let Target::Composed(c) = &self.target {
            unsafe { c.swap.Present(1, DXGI_PRESENT(0)).ok()? }
        }
        Ok(())
    }
}

/// Premultiplied BGRA for small per-card layered windows and offline images.
pub fn offscreen(
    width: u32,
    height: u32,
    dpi: f32,
    draw: impl FnOnce(&Painter) -> Result<()>,
) -> Result<Vec<u8>> {
    if width == 0
        || height == 0
        || width > 16384
        || height > 16384
        || u64::from(width) * u64::from(height) > 50_000_000
    {
        return Err(windows::core::Error::new(
            E_INVALIDARG,
            "Invalid canvas size",
        ));
    }
    let mut pixels = vec![0u8; (width * height * 4) as usize];
    unsafe {
        let f: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let wic: IWICImagingFactory =
            CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
        let bmp = wic.CreateBitmap(
            width,
            height,
            &GUID_WICPixelFormat32bppPBGRA,
            WICBitmapCacheOnLoad,
        )?;
        let props = D2D1_RENDER_TARGET_PROPERTIES {
            r#type: D2D1_RENDER_TARGET_TYPE_SOFTWARE,
            pixelFormat: format(),
            dpiX: dpi,
            dpiY: dpi,
            ..Default::default()
        };
        let p = Painter::new(f.CreateWicBitmapRenderTarget(&bmp, &props)?)?;
        p.rt.BeginDraw();
        p.rt.Clear(Some(&color(0, 0.)));
        draw(&p)?;
        p.end()?;
        drop(p);
        bmp.CopyPixels(std::ptr::null(), width * 4, &mut pixels)?;
    }

    Ok(pixels)
}

pub fn export(
    path: &std::path::Path,
    width: u32,
    height: u32,
    dpi: f32,
    draw: impl FnOnce(&Painter) -> Result<()>,
) -> std::result::Result<(), Box<dyn std::error::Error>> {
    let mut pixels = offscreen(width, height, dpi, draw)?;
    for px in pixels.as_chunks_mut::<4>().0 {
        px.swap(0, 2)
    }
    let file = std::fs::File::create_new(path)?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), width, height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header()?;
    writer.write_image_data(&pixels)?;
    writer.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn extreme_wallpaper_and_tint() {
        // Brightest white behind a dark panel, darkest black behind a light one.
        for percent in 25..=95 {
            let a = percent as f32 / 100.;
            for (color, _) in crate::layout::TINTS {
                let (mask, v) = veil(color, a);
                let y = |c: u32| {
                    ((c >> 16) & 255) as f32 * 0.3
                        + ((c >> 8) & 255) as f32 * 0.6
                        + (c & 255) as f32 * 0.1
                };
                let dark = y(color) < 128.;
                let base = (if dark { 255. } else { 0. }) * (1. - v) + y(mask) * v;
                let panel = base * (1. - a) + y(color) * a;
                if dark {
                    assert!(panel < 102.)
                } else {
                    assert!(panel > 130.)
                }
            }
        }
        assert_eq!(veil(0xeff6fd, 0.64).1, 0.);
    }
}
