//! All locations are local DIPs on a specific monitor. Store fractional anchors,
//! never physical pixels or a temporary monitor handle.
use super::grid::{self, DX, DY, EDGE, GAP};
use super::{DResult, data::*, screens::Screens};
use crate::layout::{Rect, Style, r};
use std::collections::BTreeMap;
pub const HEADER: f32 = 30.;
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub monitor: usize,
    pub b: Rect,
}
impl Place {
    pub fn pin(self, s: &Screens) -> Pin {
        let m = s.list[self.monitor];
        let anchor = |x: f32, space: f32| ((x - EDGE) / (space - 2. * EDGE).max(1.)).clamp(0., 1.);
        Pin {
            secondary: self.monitor != 0,
            x: anchor(self.b.x, m.w - self.b.w),
            y: anchor(self.b.y, m.h - self.b.h),
            locked: false,
        }
    }
}
#[derive(Debug, Clone)]
pub struct Tile {
    pub i: usize,
    pub b: Rect,
}
#[derive(Debug, Clone)]
pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub body: f32,
    pub content: f32,
    pub slots: Vec<Tile>,
    pub sections: Vec<(String, Rect)>,
}
impl Layout {
    pub fn max_scroll(&self) -> f32 {
        (self.content - self.h).max(0.)
    }
    pub fn hit(&self, point: (f32, f32), scroll: f32) -> Option<usize> {
        if point.1 < self.body || point.1 >= self.h - 3. {
            return None;
        }
        self.slots
            .iter()
            .find(|v| v.b.has((point.0, point.1 + scroll)))
            .map(|v| v.i)
    }
    pub fn scrolling(&self) -> bool {
        self.max_scroll() > 1.
    }
}
pub(super) fn sections(g: &Group, view: &Choices) -> Vec<(String, Vec<usize>)> {
    if g.files || g.items.len() < 6 {
        return vec![];
    }
    let mut parts: Vec<(String, Vec<usize>)> = vec![];
    for (i, e) in g.items.iter().enumerate() {
        let sub = match e.sub.as_str() {
            "音乐与音频" => "音乐",
            "插件与配套工具" => "插件工具",
            s => s,
        };
        if let Some((_, lst)) = parts.iter_mut().find(|(n, _)| n == sub) {
            lst.push(i)
        } else {
            parts.push((sub.to_owned(), vec![i]));
        }
    }
    let mut loose = vec![];
    parts.retain(|(title, items)| {
        if items.len() < 2 || title.is_empty() || title == "其他" {
            loose.extend_from_slice(items);
            false
        } else {
            true
        }
    });
    if parts.len() < 2 {
        return vec![];
    }
    parts.sort_by_key(|(t, v)| {
        if t == "视频" {
            0
        } else if t == "音乐" {
            1
        } else {
            20 - v.len().min(16)
        }
    });
    if let Some(order) = view.section_order.get(&g.name) {
        parts.sort_by_key(|(name, _)| order.iter().position(|v| v == name).unwrap_or(usize::MAX));
    }
    if !loose.is_empty() {
        loose.sort_unstable();
        parts.push((String::new(), loose));
    }
    parts
}
pub fn design(g: &Group, style: &Style, prefs: &Prefs, density: usize) -> Layout {
    let mut t = Layout {
        w: 336.,
        h: 48.,
        body: HEADER,
        content: 0.,
        slots: vec![],
        sections: vec![],
    };
    if g.control() {
        t.w = 360.;
        return t;
    }
    let n = g.items.len();
    let parts = if prefs.view().grouped(&g.name, style.grouped) && density < 2 {
        sections(g, prefs.view())
    } else {
        vec![]
    };
    let rows = prefs
        .view()
        .rows
        .get(&g.name)
        .copied()
        .map(usize::from)
        .unwrap_or_else(|| if g.files { 4 } else { n.div_ceil(4).max(6) });
    let cap = match density {
        0 => rows,
        1 => rows.min(3),
        2 => 2,
        _ => 1,
    }
    .max(1);
    let mut y = t.body;
    if parts.is_empty() {
        let cols = match prefs.view().display.widths.get(&g.name) {
            Some(1) => 2,
            Some(2) => 4,
            Some(3) => 6,
            _ => {
                if g.files {
                    4
                } else {
                    n.clamp(2, 4)
                }
            }
        };
        let slot = if g.files { 82. } else { 68. };
        t.w = if g.files {
            372.
        } else {
            match cols {
                2 => 180.,
                3 => 252.,
                _ => 336.,
            }
        };
        if prefs.view().display.widths.contains_key(&g.name) {
            t.w = cols as f32 * if g.files { 85. } else { 79. } + 16.;
        }
        let pitch = (t.w - 16.) / cols as f32;
        for i in 0..n {
            let alone = if n == 1 { (t.w - pitch) / 2. - 8. } else { 0. };
            let a = r(
                8. + alone + (i % cols) as f32 * pitch,
                y + (i / cols) as f32 * slot,
                pitch,
                slot,
            );
            t.slots.push(Tile { i, b: a });
        }
        y += n.div_ceil(cols) as f32 * slot;
        t.h = (t.body + slot * cap as f32 + 6.).min(y + 6.);
    } else {
        let mut floors = [y, y];
        for (k, (title, items)) in parts.iter().enumerate() {
            let col = usize::from(floors[1] < floors[0]);
            let total = items.len();
            let title_h = if title.is_empty() {
                4.
            } else {
                style.subtitle_height()
            };
            let start = floors[col];
            let height = title_h + total.div_ceil(2) as f32 * 62. + 2.;
            let area = r(6. + 166. * col as f32, start, 158., height);
            if !title.is_empty() {
                t.sections.push((title.to_owned(), area));
            }
            for (j, &i) in items.iter().enumerate() {
                let x = area.x
                    + if total == 1 {
                        48.
                    } else {
                        17. + (j % 2) as f32 * 62.
                    };
                t.slots.push(Tile {
                    i,
                    b: r(x, area.y + title_h + (j / 2) as f32 * 62., 62., 60.),
                });
            }
            floors[col] += height + if k + 1 < parts.len() { 6. } else { 0. };
        }
        y = floors[0].max(floors[1]);
        t.h = (y + 6.).min(t.body + cap as f32 * 76. + 14.);
    }
    t.content = y + 6.;
    t.h = (t.h / 12.).ceil() * 12.;
    t
}
pub fn overlap(a: Rect, b: Rect) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}
pub fn free(s: &Screens, p: Place, taken: &[Place]) -> bool {
    let m = s.list[p.monitor];
    grid::contains(m, p.b)
        && p.b.x >= EDGE - 0.1
        && p.b.y >= EDGE - 0.1
        && p.b.right() <= m.w - EDGE + 0.1
        && p.b.bottom() <= m.h - EDGE + 0.1
        && !s
            .reserved
            .iter()
            .any(|(i, b)| *i == p.monitor && overlap(p.b, b.pad(-GAP)))
        && !taken
            .iter()
            .any(|v| v.monitor == p.monitor && overlap(p.b, v.b.pad(-GAP)))
}
pub fn nearest(s: &Screens, monitor: usize, b: Rect, taken: &[Place]) -> Option<Place> {
    let m = *s.list.get(monitor)?;
    let mut best = None;
    let mut score = f32::MAX;
    let ys = grid::axis(m.h, b.h, DY);
    let xs = grid::axis(m.w, b.w, DX);
    for &y in &ys {
        for &x in &xs {
            let cost = (x - b.x).powi(2) + (y - b.y).powi(2);
            if cost >= score {
                continue;
            }
            let p = Place {
                monitor,
                b: r(x, y, b.w, b.h),
            };
            if free(s, p, taken) {
                score = cost;
                best = Some(p);
            }
        }
    }
    best
}
fn locate(t: &Layout, s: &Screens, monitor: usize, target: &Pin, taken: &[Place]) -> Option<Place> {
    let m = s.list[monitor];
    let (x, y) = (
        EDGE + (m.w - 2. * EDGE - t.w) * target.x,
        EDGE + (m.h - 2. * EDGE - t.h) * target.y,
    );
    nearest(s, monitor, r(x, y, t.w, t.h), taken)
}
pub fn plan(
    groups: &[Group],
    prefs: &Prefs,
    lib: &Library,
    style: &Style,
    s: &Screens,
) -> DResult<Vec<(Layout, Place)>> {
    let mut scoped = prefs.clone();
    let mut limited = s.clone();
    if prefs.view().display.single {
        limited.list.truncate(1);
        limited.reserved.retain(|(i, _)| *i == 0);
    }
    let s = &limited;
    let v = scoped.view_mut();
    let sig = s.signature();
    let dual = s.list.len() > 1;
    if v.resets.contains(&sig) {
        v.custom_layout = true;
    }
    for g in groups {
        let k = format!("{sig}:{}", g.name);
        if let Some(&pin) = v.pins.get(&k) {
            v.pins.insert(slot(&g.name, dual), pin);
        }
        if let Some(&n) = v.rows.get(&k) {
            v.rows.insert(g.name.clone(), n);
        }
    }
    let base = standard(groups, &scoped, lib, style, s).ok();
    if let Some(plan) = &base
        && (prefs.view().display.mode != 0 || !prefs.view().display.widths.is_empty())
    {
        return Ok(plan.clone());
    }
    super::fit::improve(groups, &scoped, style, s, base)
        .ok_or_else(|| "空间不足，保留上一个可用桌面。".into())
}
fn standard(
    groups: &[Group],
    prefs: &Prefs,
    lib: &Library,
    style: &Style,
    s: &Screens,
) -> DResult<Vec<(Layout, Place)>> {
    for density in 0..=3 {
        let mut todo = Vec::new();
        let dual = s.list.len() > 1;
        for (i, g) in groups.iter().enumerate() {
            let mut t = design(
                g,
                style,
                prefs,
                if g.files && dual && !prefs.view().rows.contains_key(&g.name) {
                    density.max(2)
                } else {
                    density
                },
            );
            grid::size(&mut t, None);
            let explicit = prefs.view().pins.contains_key(&slot(&g.name, dual));
            let mut pin = prefs.position(lib, &g.name, dual);
            if (g.files || prefs.view().display.mode != 0) && !explicit {
                pin = None
            }
            let weight = if explicit {
                0
            } else if g.control() {
                1
            } else if g.files {
                2
            } else if pin.is_some() {
                3
            } else {
                4
            };
            todo.push((i, t, pin, weight));
        }
        todo.sort_by_key(|(_, t, pin, weight)| {
            (*weight, !pin.is_some_and(|p| p.locked), -(t.h as i32))
        });
        let mut taken = vec![];
        let mut plan = BTreeMap::new();
        let mut heights = [EDGE, EDGE];
        for (i, t, pin, _) in todo {
            let g = &groups[i];
            let target = pin.unwrap_or(Pin {
                secondary: g.files && dual,
                x: if g.control()
                    || prefs.view().display.mode == 2
                    || prefs.view().display.mode == 4 && i % 2 == 0
                {
                    1.
                } else {
                    0.
                },
                y: if (prefs.view().display.mode == 3
                    || prefs.view().display.mode == 0 && prefs.view().seed == Some(1))
                    && !g.control()
                {
                    1.
                } else {
                    0.
                },
                locked: false,
            });
            let monitor = usize::from(target.secondary && dual);
            let suggested = if g.files && pin.is_none() && dual && prefs.view().display.mode == 0 {
                let m = s.list[1];
                let col = usize::from(heights[0] > heights[1]);
                let x = if col == 0 { EDGE } else { m.w - t.w - EDGE };
                let pos = nearest(s, 1, r(x, heights[col], t.w, t.h), &taken);
                if let Some(v) = pos {
                    heights[usize::from(v.b.cx() > m.w / 2.)] = v.b.bottom() + GAP;
                }
                pos
            } else {
                locate(&t, s, monitor, &target, &taken)
            };
            let dest = suggested.or_else(|| {
                (0..s.list.len())
                    .filter(|k| *k != monitor)
                    .find_map(|k| locate(&t, s, k, &target, &taken))
            });
            let Some(pos) = dest else { break };
            taken.push(pos);
            plan.insert(i, (t, pos));
        }
        if plan.len() == groups.len() {
            return Ok(plan.into_values().collect());
        }
    }
    Err("屏幕剩余空间不足，请先减少桌面上的分组。保留 Windows 原桌面。".into())
}
