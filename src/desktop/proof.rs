//! Render the actual card design at current monitor geometry. Only the app's
//! surfaces are drawn, never the user's desktop background or other windows.
//! Filenames are replaced before rendering. Application labels remain local.
use super::{DResult, data, layout, paint, screens};
use std::{fs::File, path::Path};
pub fn render(args: &[String]) -> DResult<()> {
    let dest = Path::new(args.get(1).ok_or("需要指定新的 PNG 输出文件")?);
    if !dest
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
    {
        return Err("请指定 PNG 文件".into());
    }
    let mut map = screens::read()?;
    let portrait = args.iter().any(|s| s == "--portrait");
    if portrait {
        let mut m = map
            .list
            .iter()
            .find(|m| m.h > m.w)
            .copied()
            .ok_or("无竖屏")?;
        m.x = 0;
        m.y = 0;
        m.primary = true;
        map = screens::Screens {
            list: vec![m],
            reserved: vec![],
        };
    }
    let m_index = args
        .get(2)
        .and_then(|x| x.parse::<usize>().ok())
        .unwrap_or(0);
    let monitor = *map.list.get(m_index).ok_or("屏幕不可用")?;
    let lib = data::Library::load()?;
    let prefs = data::Prefs::read()?;
    let weather = super::weather::Weather::new(&prefs.weather);
    let style = crate::input::load();
    let mut groups = lib.collect(&prefs)?;
    let current = if portrait {
        vec![]
    } else {
        screens::live_rects(&map)?
    };
    let plan = layout::plan(&groups, &prefs, &lib, &style, &map)?;
    let mut cache = paint::Cache::new()?;
    let w = (monitor.w * monitor.scale).round() as usize;
    let h = (monitor.h * monitor.scale).round() as usize;
    if w * h > 40_000_000 {
        return Err("预览尺寸过大".into());
    }
    let mut out = vec![0u8; w * h * 4];
    for (y, row) in out.chunks_mut(w * 4).enumerate() {
        for px in row.as_chunks_mut::<4>().0.iter_mut() {
            let t = (y as f32 / h as f32 * 47.) as u8;
            px.copy_from_slice(&[92 - t, 129 - t, 169 - t, 255]);
        }
    }
    let (mut matching, mut total, mut fully, mut all, mut scroll) = (0, 0, 0, 0, 0);
    for (g, (l, pos)) in groups.iter_mut().zip(plan) {
        if pos.monitor != m_index {
            continue;
        }
        for (i, file) in g.items.iter_mut().filter(|f| f.kind.is_some()).enumerate() {
            let ext = griddesk_preview::ext(&file.title);
            let suffix = if ext.is_empty()
                || ext.len() > 6
                || file.kind == Some(griddesk_preview::Kind::Folder)
            {
                String::new()
            } else {
                format!(".{ext}")
            };
            file.title = format!("{}样例{:02}{suffix}", g.name, i + 1);
        }
        let b = monitor.native(pos.b);
        total += 1;
        if current
            .iter()
            .any(|(k, a)| *k == m_index && monitor.native(*a) == b)
        {
            matching += 1
        }
        let f = paint::Frame {
            group: g,
            layout: &l,
            style: &style,
            scene: &prefs.view().name,
            weather: &weather.display,
            pending: lib.pending(&prefs),
            scroll: 0.,
            hover: if args.iter().any(|v| v == "--hint") && g.name == "影音娱乐" {
                Some(paint::Part::Moving)
            } else {
                None
            },
            selection: &Default::default(),
            marquee: None,
            preview: None,
            badge_name: None,
            recycle_warning: false,
            locked: false,
        };
        let pixels = f.pixels(&mut cache, &map, pos)?;
        let cols = (b.right - b.left) as usize;
        let left = (b.left - monitor.x) as usize;
        let top = (b.top - monitor.y) as usize;
        if left + cols > w || top + (b.bottom - b.top) as usize > h {
            return Err("卡片越过可用区域".into());
        }
        for (y, row) in pixels.chunks_exact(cols * 4).enumerate() {
            for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                let off = ((y + top) * w + x + left) * 4;
                for ch in 0..3 {
                    out[off + ch] = (u16::from(pixel[2 - ch])
                        + u16::from(out[off + ch]) * (255 - u16::from(pixel[3])) / 255)
                        .min(255) as u8;
                }
            }
        }
        let visible = l.slots.iter().filter(|v| v.b.bottom() <= l.h - 2.).count();
        fully += visible;
        all += l.slots.len();
        if l.scrolling() {
            scroll += 1;
        }
        println!("{} {visible}/{}  {}x{}", g.name, l.slots.len(), l.w, l.h);
    }
    println!(
        "source={}x{} verified_positions={matching}/{total} visible_items={fully}/{all} scroll_cards={scroll}",
        w, h
    );
    let file = File::create_new(dest)?;
    let mut png = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    let mut outpng = png.write_header()?;
    outpng.write_image_data(&out)?;
    outpng.finish()?;
    Ok(())
}
