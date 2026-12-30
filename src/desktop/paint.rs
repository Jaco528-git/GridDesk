//! Each card owns only its own rectangle. Never sample the desktop or wallpaper.
use super::{
    DResult,
    data::{Group, Item},
    layout::{HEADER, Layout, Place},
    screens::Screens,
    wide,
};
use crate::{
    graphics::{self, Painter},
    icons,
    layout::{Metric, Rect, Style, TINTS, r},
};
use griddesk_preview::Source;
use std::{
    collections::{BTreeSet, HashMap},
    mem::size_of,
};
use windows::{
    Win32::{
        Foundation::*,
        Graphics::{Gdi::*, Imaging::*},
        System::Com::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::{PCWSTR, Result},
};

pub struct Cache {
    images: HashMap<String, Option<IWICBitmap>>,
    wic: IWICImagingFactory,
}
impl Cache {
    pub fn new() -> Result<Self> {
        Ok(Self {
            images: HashMap::new(),
            wic: unsafe { CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)? },
        })
    }
    fn load(&self, path: &str) -> Result<IWICBitmap> {
        unsafe {
            if path == "@griddesk" {
                let m: HINSTANCE = GetModuleHandleW(None)?.into();
                let icon = HICON(
                    LoadImageW(
                        Some(m),
                        PCWSTR(101usize as *const u16),
                        IMAGE_ICON,
                        64,
                        64,
                        LR_DEFAULTCOLOR,
                    )?
                    .0,
                );
                let result = self.wic.CreateBitmapFromHICON(icon);
                let _ = DestroyIcon(icon);
                return result;
            }
            let game_icon = super::steam::uri_id(path)
                .or_else(|| super::steam::link_id(path))
                .and_then(super::steam::icon);
            if game_icon.is_none() && super::steam::uri_id(path).is_some() {
                return Err(windows::core::Error::from(E_FAIL));
            }
            let path = game_icon.as_deref().unwrap_or(path);
            let name = wide(path);
            if game_icon.is_some() {
                // Read the artwork rather than trusting the Shell's cached generic document icon.
                let decode = || -> Result<IWICBitmap> {
                    let decoder = self.wic.CreateDecoderFromFilename(
                        PCWSTR(name.as_ptr()),
                        None,
                        GENERIC_READ,
                        WICDecodeMetadataCacheOnLoad,
                    )?;
                    let mut frame = decoder.GetFrame(0)?;
                    let mut best = u32::MAX;
                    for i in 0..decoder.GetFrameCount()?.min(64) {
                        let Ok(candidate) = decoder.GetFrame(i) else {
                            continue;
                        };
                        let (mut x, mut y) = (0, 0);
                        if candidate.GetSize(&mut x, &mut y).is_err() {
                            continue;
                        }
                        if x > 512 || y > 512 || x == 0 || y == 0 {
                            continue;
                        }
                        let cost = x.abs_diff(96) + if x < 64 { 512 } else { 0 };
                        if cost < best {
                            frame = candidate;
                            best = cost;
                        }
                    }
                    if best == u32::MAX {
                        return Err(windows::core::Error::from(E_FAIL));
                    }
                    let converted = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &frame)?;
                    self.wic
                        .CreateBitmapFromSource(&converted, WICBitmapCacheOnLoad)
                };
                if let Ok(bitmap) = decode() {
                    return Ok(bitmap);
                }
            }
            let item: IShellItemImageFactory =
                SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None)?;
            let raw = item.GetImage(
                SIZE { cx: 96, cy: 96 },
                SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
            )?;
            let result = self.wic.CreateBitmapFromHBITMAP(
                raw,
                HPALETTE::default(),
                WICBitmapUsePremultipliedAlpha,
            );
            let _ = DeleteObject(raw.into());
            result
        }
    }
    pub fn image(&mut self, p: &Painter, path: &str, a: Rect) -> bool {
        if !self.images.contains_key(path) {
            let pic = self.load(path).ok();
            self.images.insert(path.to_owned(), pic);
        }
        self.images
            .get(path)
            .and_then(Option::as_ref)
            .is_some_and(|b| p.bitmap(b, a))
    }
    pub fn stats(&self) -> (usize, usize) {
        (
            self.images.len(),
            self.images.values().filter(|i| i.is_some()).count(),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Moving,
    Heading,
    Menu,
    Icon(usize),
    Section(usize),
    Content,
    Track,
    Scene,
    Pending,
}
// The same split points govern the painted controls and pointer hit tests.
pub(super) fn pending_area(l: &Layout) -> Option<Rect> {
    (l.w >= 352.).then(|| r(controls(l.w).0 - 76., l.h * 0.5 - 14., 72., 28.))
}
fn controls(w: f32) -> (f32, f32) {
    let gear = w - 46.;
    let split = (w * 0.59).min(gear - 73.).max(80.);
    (split, gear)
}
fn weather_icon(
    p: &Painter,
    weather: &super::weather::Display,
    cx: f32,
    cy: f32,
    fg: u32,
    dark: bool,
) {
    let Some(code) = weather.code else {
        let a = r(cx - 10., cy - 9., 20., 19.);
        p.stroke(a, 4., fg, 0.86, 1.55);
        p.fill(r(cx - 10., cy - 4., 20., 1.5), 0., fg, 0.88);
        for x in [cx - 5., cx + 5.] {
            p.fill(r(x - 0.9, cy - 11., 1.8, 4.), 0.8, fg, 1.);
        }
        for x in [cx - 4., cx, cx + 4.] {
            p.disk(x, cy + 2., 1., fg, 1.);
        }
        return;
    };
    if code <= 2 {
        let (x, y, radius) = if code == 0 {
            (cx, cy, 7.2)
        } else {
            (cx - 4.5, cy - 4., 7.)
        };
        if code == 0 {
            for k in 0..8 {
                let (sy, sx) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
                p.polyline(
                    &[(x + sx * 9.7, y + sy * 9.7), (x + sx * 12.6, y + sy * 12.6)],
                    0xf5a020,
                    1.8,
                );
            }
        }
        p.disk(x, y, radius, 0xffb337, 1.);
        p.disk(x - 0.6, y - 1., radius - 1., 0xffce57, 1.);
        if code == 0 {
            return;
        }
    }
    let cloud = if dark { 0xe3f3ff } else { 0xf9fdff };
    let shadow = if dark { 0x88a9d0 } else { 0x779ace };
    let y = if code <= 3 { cy + 2. } else { cy - 2. };
    for (off, c) in [(1.1, shadow), (0., cloud)] {
        p.disk(cx - 6., y + off + 1., 5.5, c, 1.);
        p.disk(cx + 0.3, y + off - 0.6, 7.1, c, 1.);
        p.disk(cx + 7., y + off + 1.8, 4.7, c, 1.);
        p.fill(r(cx - 6., y + off, 13., 6.5), 0., c, 1.);
    }
    match code {
        45 | 48 => {
            for y in [cy + 8., cy + 11.] {
                p.fill(r(cx - 8., y, 16., 1.4), 0.7, fg, 0.73);
            }
        }
        95.. => p.polyline(
            &[
                (cx + 1., cy + 4.),
                (cx - 2., cy + 8.),
                (cx + 2., cy + 8.),
                (cx - 1., cy + 13.),
            ],
            0xffb12d,
            2.1,
        ),
        71..=77 | 85 | 86 => {
            for dx in [-6., 0., 6.] {
                p.disk(cx + dx, cy + 9., 1.7, cloud, 1.);
            }
        }
        51.. => {
            for dx in [-5., 1., 7.] {
                p.polyline(
                    &[(cx + dx, cy + 7.), (cx + dx - 1.5, cy + 11.)],
                    0x378ef4,
                    1.7,
                );
            }
        }
        _ => {}
    }
}
fn cog(p: &Painter, x: f32, y: f32, color: u32) {
    let mut pts = Vec::new();
    for k in 0..8 {
        for (off, rr) in [
            (0., 7.45),
            (0.19, 7.45),
            (0.3, 9.55),
            (0.68, 9.55),
            (0.8, 7.45),
        ] {
            let (sy, sx) = ((k as f32 + off) * std::f32::consts::FRAC_PI_4).sin_cos();
            pts.push((x + sx * rr, y + sy * rr));
        }
    }
    pts.push(pts[0]);
    p.polyline(&pts, color, 1.65);
    p.ring(x, y, 3.05, color, 1.6);
}
pub fn hit(l: &Layout, g: &Group, pt: (f32, f32), scroll: f32) -> Part {
    let (x, y) = pt;
    if g.control() {
        let (split, gear) = controls(l.w);
        return if x < split {
            Part::Heading
        } else if x < gear {
            Part::Scene
        } else {
            Part::Menu
        };
    }
    if y < HEADER {
        return if x > l.w - 36. {
            Part::Menu
        } else {
            Part::Heading
        };
    }
    if x >= l.w - 10. && l.scrolling() {
        return Part::Track;
    }
    if let Some(i) = l.hit(pt, scroll) {
        return Part::Icon(i);
    }
    if !g.files
        && let Some(s) = super::arrange::section(l, pt, scroll)
        && pt.1 + scroll
            < l.sections[s].1.y
                + l.slots
                    .iter()
                    .filter(|t| l.sections[s].1.has((t.b.cx(), t.b.cy())))
                    .map(|t| t.b.y - l.sections[s].1.y)
                    .reduce(f32::min)
                    .unwrap_or(0.)
    {
        return Part::Section(s);
    }
    Part::Content
}
pub struct Frame<'a> {
    pub group: &'a Group,
    pub layout: &'a Layout,
    pub style: &'a Style,
    pub scene: &'a str,
    pub weather: &'a super::weather::Display,
    pub pending: usize,
    pub scroll: f32,
    pub hover: Option<Part>,
    pub selection: &'a BTreeSet<String>,
    pub marquee: Option<Rect>,
    pub preview: Option<(Part, (f32, f32))>,
    pub recycle_warning: bool,
    pub badge_name: Option<&'a str>,
    pub locked: bool,
}
impl Frame<'_> {
    pub fn pixels(&self, cache: &mut Cache, s: &Screens, place: Place) -> Result<Vec<u8>> {
        let m = s.list[place.monitor];
        let area = m.native(place.b);
        graphics::offscreen(
            (area.right - area.left) as u32,
            (area.bottom - area.top) as u32,
            m.scale * 96.,
            |p| {
                self.draw(p, cache);
                if self.hover == Some(Part::Moving) {
                    grid_hint(p, self.layout, self.style);
                }
                Ok(())
            },
        )
    }
    pub fn draw(&self, p: &Painter, cache: &mut Cache) {
        let l = self.layout;
        let g = self.group;
        let st = self.style;
        let dark = st.tint == 5;
        let fg = if dark { 0xf6faff } else { 0x142338 };
        let low = if dark { 0xd0dff3 } else { 0x36516e };
        let blue = if dark { 0xb3d9ff } else { 0x174f9c };
        let width = l.w;
        let height = l.h;
        let body = r(0., 0., width, height);
        let a = st.get(Metric::Opacity) as f32 / 100.;
        let base = if dark { 0x091221 } else { 0xedf6ff };
        let rad = st.get(Metric::Corner) as f32;
        p.fill(body, rad, base, (0.48 - a * 0.28).max(0.));
        p.fill(body, rad, TINTS[st.tint].0, a);
        p.stroke(body.pad(0.55), rad, 0xffffff, 0.72, 1.);
        if g.control() {
            if self.recycle_warning {
                p.text(
                    "未确认全部回收，请检查原目录和回收站",
                    body.pad(4.),
                    if width < 260. { 10. } else { 12. },
                    fg,
                    true,
                    true,
                );
                return;
            }
            let (split, gear) = controls(width);
            let cy = height * 0.5;
            if width >= 246. {
                weather_icon(p, self.weather, 24., cy, fg, dark);
            }
            let left = if width >= 246. { 46. } else { 10. };
            let mut end = split;
            if self.pending > 0
                && let Some(b) = pending_area(l)
            {
                end = b.x;
                p.fill(
                    b,
                    7.,
                    blue,
                    if self.hover == Some(Part::Pending) {
                        0.23
                    } else {
                        0.13
                    },
                );
                p.text(
                    &format!("待归入 {}", self.pending),
                    b,
                    11.5,
                    blue,
                    true,
                    true,
                );
            }
            p.text(
                &self.weather.text,
                r(left, 0., end - left - 5., height),
                if width < 310. || self.weather.stale {
                    12.
                } else {
                    14.
                },
                fg,
                true,
                false,
            );
            p.fill(r(split - 0.5, cy - 11., 1., 22.), 0.5, fg, 0.24);
            let tab = r(split + 6., cy - 16., gear - split - 8., 32.);
            if self.hover == Some(Part::Scene) {
                p.fill(tab, 8., fg, 0.085);
            }
            p.text(
                self.scene,
                r(tab.x + 2., tab.y, tab.w - 21., tab.h),
                13.,
                fg,
                true,
                true,
            );
            let x = tab.right() - 13.;
            p.polyline(
                &[(x - 4.7, cy - 2.), (x, cy + 2.1), (x + 4.7, cy - 2.)],
                fg,
                1.5,
            );
            if self.hover == Some(Part::Menu) {
                p.disk(gear + 19., cy, 16., fg, 0.09);
            }
            cog(p, gear + 19., cy, fg);
            if self.pending > 0 {
                p.disk(gear + 29., cy - 10., 3., blue, 1.);
            }
            return;
        }
        let title_size = st.get(Metric::Title) as f32;
        badge(
            p,
            self.badge_name.unwrap_or(&g.name),
            r(10., 6., 18., 18.),
            dark,
        );
        let detail = match self.hover {
            Some(Part::Icon(i)) if width > 220. => g.items.get(i),
            _ => None,
        };
        let caption = if let Some((source, at)) = self.preview {
            let zone = super::arrange::section(l, at, self.scroll);
            let hint = if !super::arrange::inside(l, at) {
                "松开取消".into()
            } else if matches!(source, Part::Section(_)) {
                if zone.is_some() {
                    "松开调整小组顺序".into()
                } else {
                    "拖到另一个小组".into()
                }
            } else if let Some(i) = zone {
                format!("放入 · {}", l.sections[i].0)
            } else if !l.sections.is_empty() {
                "放在组外".into()
            } else {
                "松开调整顺序".into()
            };
            Some(hint)
        } else {
            detail.map(|v| {
                let source = v.source.map_or("", |s| s.label());
                if source.is_empty() {
                    v.title.clone()
                } else {
                    format!("{} · {}", source, v.title)
                }
            })
        };
        let center_margin = if width >= 226. { 73. } else { 39. };
        let top = r(center_margin, 0., width - center_margin * 2., HEADER);
        if let Some(ref text) = caption {
            p.text(text, r(34., 0., width - 107., HEADER), 11.4, fg, true, true)
        } else {
            p.title(&g.name, top, title_size, fg)
        }
        let count = format!("{}", g.items.len());
        if width >= 226. {
            p.text(
                &count,
                r(width - 67., 0., 31., HEADER),
                11.,
                low,
                false,
                true,
            );
        }
        if self.locked {
            p.disk(
                if width >= 226. { width - 70. } else { 32. },
                HEADER / 2.,
                2.4,
                blue,
                0.96,
            );
        }
        let button = r(width - 33., 3., 27., 24.);
        if self.hover == Some(Part::Menu) {
            p.fill(button, 5., fg, 0.11);
        }
        for k in -1..=1 {
            p.disk(button.cx() + k as f32 * 5.3, button.cy(), 1.45, fg, 0.85);
        }
        let clip = r(3., l.body - 1., width - 6., height - l.body - 3.);
        p.clipped(clip, || {
            for (i, (text, b)) in l.sections.iter().enumerate() {
                let a = b.shift(0., -self.scroll);
                let col = match (i % 4, dark) {
                    (0, false) => 0x4188e4,
                    (1, false) => 0xdc657f,
                    (2, false) => 0x159b8b,
                    (0, true) => 0x93ccff,
                    (1, true) => 0xffafbe,
                    _ => 0xa999fa,
                };
                p.fill(
                    a,
                    rad.min(6.),
                    if dark {
                        0xffffff
                    } else if i % 2 == 0 {
                        0xf7fcff
                    } else {
                        0xfff2f6
                    },
                    if dark { 0.06 } else { 0.40 },
                );
                p.stroke(a.pad(0.45), rad.min(6.), 0xffffff, 0.53, 0.85);
                p.fill(r(a.x + 6., a.y, a.w - 12., 1.7), 0.8, col, 0.92);
                p.title(
                    text,
                    r(a.x + 4., a.y + 2., a.w - 8., st.subtitle_height() - 2.),
                    st.get(Metric::Subtitle) as f32,
                    fg,
                );
            }
            for tile in &l.slots {
                let b = tile.b.shift(0., -self.scroll);
                if b.bottom() < clip.y || b.y >= clip.bottom() {
                    continue;
                }
                let item = &g.items[tile.i];
                let selected = self.selection.contains(&item.id);
                if selected || self.hover == Some(Part::Icon(tile.i)) {
                    let color = if dark { 0xb5e3ff } else { 0x3580dc };
                    p.fill(b.pad(1.5), 6., color, if selected { 0.24 } else { 0.105 });
                    if selected {
                        p.stroke(
                            b.pad(1.5),
                            6.,
                            if dark { 0xb0d5ff } else { 0x306fd3 },
                            0.87,
                            1.,
                        );
                    }
                }
                draw_item(p, cache, b, item, st, fg, dark);
            }
            if let Some((source, at)) = self.preview
                && super::arrange::inside(l, at)
            {
                let (x, y) = at;
                let area = super::arrange::section(l, at, self.scroll);
                if let Some(i) = area {
                    let b = l.sections[i].1.shift(0., -self.scroll);
                    p.stroke(b.pad(1.), 6., blue, 0.9, 1.6);
                }
                match source {
                    Part::Icon(n) => {
                        if let Some(i) = l.hit(at, self.scroll)
                            && let Some(tile) = l.slots.iter().find(|t| t.i == i)
                        {
                            let b = tile.b.shift(0., -self.scroll).pad(1.5);
                            p.fill(b, 5., blue, 0.14);
                            p.stroke(b, 5., blue, 0.93, 1.5);
                        }
                        if let Some(tile) = l.slots.iter().find(|t| t.i == n) {
                            let b = r(
                                x - tile.b.w * 0.5,
                                y - tile.b.h * 0.5 - 12.,
                                tile.b.w,
                                tile.b.h,
                            );
                            p.fill(b, 7., base, 0.88);
                            draw_item(p, cache, b, &g.items[n], st, fg, dark);
                        }
                    }
                    Part::Section(i) => {
                        let b = r((x - 54.).clamp(0., width - 108.), y - 24., 108., 26.);
                        p.fill(b, 6., base, 0.93);
                        p.title(&l.sections[i].0, b, 12., fg);
                    }
                    _ => {}
                }
            }
            if let Some(b) = self.marquee {
                p.fill(b, 1., 0x3389f7, 0.18);
                p.stroke(b, 1., 0x2470ca, 0.95, 1.);
            }
        });
        if l.scrolling() {
            let track = r(width - 6., l.body + 2., 3.5, height - l.body - 9.);
            let frac = self.scroll / l.max_scroll();
            let len = (track.h * track.h / (l.content - l.body)).clamp(21., track.h);
            p.fill(track, 1.75, low, 0.085);
            p.fill(
                r(track.x, track.y + frac * (track.h - len), track.w, len),
                1.75,
                low,
                if self.hover == Some(Part::Track) {
                    0.82
                } else {
                    0.45
                },
            );
        }
    }
}
fn grid_hint(p: &Painter, l: &Layout, style: &Style) {
    use super::grid::{DX, DY, GAP, label, span};
    let b = r(0., 0., l.w, l.h);
    let rad = style.get(Metric::Corner) as f32;
    let blue = 0x207bff;
    p.fill(b, rad, 0x4ca9ff, 0.14);
    p.stroke(b.pad(1.8), rad, 0xebf6ff, 0.98, 3.);
    p.stroke(b.pad(1.55), rad, blue, 1., 2.1);
    for col in 1..span(l.w, DX) {
        let x = col as f32 * DX - GAP / 2.;
        p.fill(r(x - 0.5, 5., 1., l.h - 10.), 0., 0x1873ef, 0.30);
    }
    for row in 1..span(l.h, DY) {
        let y = row as f32 * DY - GAP / 2.;
        p.fill(r(5., y - 0.5, l.w - 10., 1.), 0., 0x1873ef, 0.30);
    }
    let chip = r(l.w / 2. - 52., l.h / 2. - 14., 104., 28.);
    p.shadow(chip, 8., 0.12);
    p.fill(chip, 8., 0x165fcb, 0.98);
    p.text(&label(b), chip, 12.5, 0xffffff, true, true);
}
fn draw_item(
    p: &Painter,
    cache: &mut Cache,
    b: Rect,
    item: &Item,
    st: &Style,
    fg: u32,
    dark: bool,
) {
    let file = item.kind.is_some();
    let compact = file && b.h < 68.;
    let label_height = if compact {
        26.
    } else if file {
        32.
    } else {
        15.
    };
    let d = f32::from(st.get(Metric::Icon))
        .min(b.h - label_height - 5.)
        .min(b.w - 13.)
        .max(18.);
    let area = r(b.cx() - d / 2., b.cy() - (d + 2. + label_height) / 2., d, d);
    if let Some(kind) = item.kind {
        icons::file(p, area, kind, &item.title, false);
        let dot = match (item.source, dark) {
            (Some(Source::Desktop), true) => 0x94cfff,
            (Some(Source::Desktop), false) => 0x2277ce,
            (_, true) => 0xffb0c5,
            _ => 0xba4566,
        };
        p.disk(area.right() + 4., area.y + 4., 3., dot, 1.);
        p.ring(area.right() + 4., area.y + 4., 3., 0xf7faff, 0.8);
        p.wrapped(
            &item.title,
            r(b.x + 3., area.bottom() + 2., b.w - 6., label_height),
            if compact { 10.5 } else { 11.3 },
            fg,
            true,
        );
    } else {
        if !cache.image(p, &item.path, area) {
            p.shade(area, 7., 0x72bbf7, 0x3564ca, 1.);
            p.text(
                &item.title.chars().take(1).collect::<String>(),
                area,
                17.,
                0xffffff,
                true,
                true,
            );
        }
        let label = match item.title.as_str() {
            "Google Chrome" => "Chrome",
            "Microsoft Edge" => "Edge",
            "Epic Games Launcher" => "Epic Games",
            "Microsoft Teams" => "Teams",
            "Spotify Music" => "Spotify",
            "网易云音乐 UWP" => "网易云音乐",
            s => s,
        };
        p.text(
            label,
            r(b.x + 1., area.bottom() + 2., b.w - 2., 15.),
            if b.w < 60. { 10.6 } else { 11. },
            fg,
            false,
            true,
        );
    }
}
pub(super) fn badge(p: &Painter, title: &str, b: Rect, dark: bool) {
    use griddesk_preview::KINDS;
    if let Some(k) = KINDS.into_iter().find(|k| k.label() == title) {
        icons::file(p, b, k, "", false);
        return;
    }
    let (color, glyph) = match title {
        "常用入口" => (0xd98219, 0),
        "日常办公" => (0x2d70d8, 1),
        "文献与写作" => (0x197f87, 2),
        "AI 助手" => (0x6556da, 3),
        "社交通讯" => (0x118779, 4),
        "浏览器" => (0x2581bd, 5),
        "影音娱乐" => (0xc84e75, 6),
        "系统工具" => (0x456383, 7),
        "游戏平台" => (0x6556da, 8),
        "游戏插件" => (0x2874c6, 9),
        "游戏" => (0x167e93, 10),
        _ => (0x3d78c4, 11),
    };
    p.start_icon(b);
    p.fill(
        r(1., 1., 42., 42.),
        11.,
        color,
        if dark { 1. } else { 0.96 },
    );
    let c = 0xffffff;
    match glyph {
        0 => p.polygon(
            &[
                (22., 7.),
                (26., 17.),
                (37., 17.),
                (28., 24.),
                (31., 35.),
                (22., 29.),
                (13., 35.),
                (16., 24.),
                (7., 17.),
                (18., 17.),
            ],
            c,
            1.,
        ),
        1 => {
            p.stroke(r(8., 14., 28., 19.), 3., c, 1., 2.7);
            p.stroke(r(16., 9., 12., 5.), 2., c, 1., 2.5);
            p.line(8., 22., 36., 22., c, 2.5);
            p.disk(22., 23., 2.6, c, 1.);
        }
        2 => {
            p.stroke(r(11., 7., 22., 30.), 3., c, 1., 2.8);
            for y in [15., 22., 29.] {
                p.line(16., y, 28., y, c, 2.3);
            }
        }
        3 => {
            p.polygon(
                &[
                    (19., 6.),
                    (23., 17.),
                    (34., 21.),
                    (23., 25.),
                    (19., 36.),
                    (15., 25.),
                    (5., 21.),
                    (15., 17.),
                ],
                c,
                1.,
            );
            p.disk(32., 10., 3., c, 1.);
        }
        4 => {
            p.fill(r(7., 10., 30., 21.), 9., c, 1.);
            p.polygon(&[(13., 27.), (13., 36.), (23., 28.)], c, 1.);
            for x in [15., 22., 29.] {
                p.disk(x, 20., 1.8, color, 1.)
            }
        }
        5 => {
            p.ring(22., 22., 14., c, 2.5);
            p.line(8., 22., 36., 22., c, 2.);
            p.stroke(r(16., 8., 12., 28.), 6., c, 1., 2.3);
        }
        6 => p.polygon(&[(15., 9.), (35., 22.), (15., 35.)], c, 1.),
        7 => {
            for y in [13., 22., 31.] {
                p.line(8., y, 36., y, c, 2.5);
                p.disk(if y == 22. { 28. } else { 16. }, y, 4., c, 1.);
            }
        }
        8 => {
            for y in [12., 21., 30.] {
                p.polyline(&[(8., y), (22., y + 6.), (36., y)], c, 3.);
            }
        }
        9 => {
            p.polyline(&[(13., 8.), (13., 17.), (31., 17.), (31., 8.)], c, 3.);
            p.stroke(r(10., 17., 24., 12.), 4., c, 1., 3.);
            p.line(22., 29., 22., 37., c, 3.);
        }
        10 => {
            p.stroke(r(6., 13., 32., 19.), 9., c, 1., 3.);
            p.line(11., 22., 21., 22., c, 2.);
            p.line(16., 17., 16., 27., c, 2.);
            p.disk(28., 24., 2., c, 1.);
            p.disk(32., 20., 2., c, 1.);
        }
        _ => {
            for x in [10., 24.] {
                for y in [10., 24.] {
                    p.fill(r(x, y, 10., 10.), 2., c, 1.);
                }
            }
        }
    }
    p.end_icon();
}
pub fn update(h: HWND, b: RECT, pixels: &[u8]) -> DResult<()> {
    let (w, ht) = (b.right - b.left, b.bottom - b.top);
    if w <= 0 || ht <= 0 || pixels.len() != w as usize * ht as usize * 4 {
        return Err("像素缓冲区尺寸不符".into());
    }
    unsafe {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -ht,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut ptr = std::ptr::null_mut();
        let bmp = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut ptr, None, 0)?;
        let dc = CreateCompatibleDC(None);
        if dc.is_invalid() || ptr.is_null() {
            let _ = DeleteObject(bmp.into());
            if !dc.is_invalid() {
                let _ = DeleteDC(dc);
            }
            return Err("无法创建图形缓冲区".into());
        }
        std::ptr::copy_nonoverlapping(pixels.as_ptr(), ptr.cast(), pixels.len());
        let old = SelectObject(dc, bmp.into());
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        let res = UpdateLayeredWindow(
            h,
            None,
            Some(&POINT {
                x: b.left,
                y: b.top,
            }),
            Some(&SIZE { cx: w, cy: ht }),
            Some(dc),
            Some(&POINT::default()),
            COLORREF(0),
            Some(&blend),
            ULW_ALPHA,
        );
        let _ = SelectObject(dc, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(dc);
        res?;
    }
    Ok(())
}
