//! The same DIP grid underlies drag, automatic packing and saved placement.
//! Physical pixels change with DPI. The number of occupied cells does not.
use super::{layout::Layout, screens::Monitor};
use crate::layout::Rect;
pub const DX: f32 = 65.5;
pub const DY: f32 = 62.;
pub const GAP: f32 = 10.;
pub const EDGE: f32 = 12.;
pub fn span(length: f32, pitch: f32) -> usize {
    ((length + GAP) / pitch).round().max(1.) as usize
}
pub fn capacity(space: f32, pitch: f32) -> usize {
    ((space - 2. * EDGE + GAP) / pitch).floor().max(0.) as usize
}
pub fn start(space: f32, pitch: f32) -> f32 {
    ((space - capacity(space, pitch) as f32 * pitch + GAP) * 0.5).max(EDGE)
}
pub fn axis(space: f32, size: f32, pitch: f32) -> Vec<f32> {
    let n = capacity(space, pitch);
    let length = span(size, pitch);
    if length > n {
        return vec![];
    }
    let first = start(space, pitch);
    (0..=n - length).map(|j| first + j as f32 * pitch).collect()
}
pub fn label(b: Rect) -> String {
    format!("{} 行 × {} 列", span(b.h, DY), span(b.w, DX))
}
fn same(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.03
}
pub fn contains(m: Monitor, b: Rect) -> bool {
    let integral = |v: f32| same(v, v.round());
    integral((b.x - start(m.w, DX)) / DX)
        && integral((b.y - start(m.h, DY)) / DY)
        && integral((b.w + GAP) / DX)
        && integral((b.h + GAP) / DY)
}
pub fn scroll(t: &Layout, y: f32) -> f32 {
    let d = if t.sections.is_empty() {
        t.slots.first().map_or(1., |v| v.b.h)
    } else {
        1.
    };
    ((y / d).round() * d).clamp(0., t.max_scroll())
}
pub fn round_height(height: f32) -> f32 {
    ((height + GAP) / DY).ceil().max(1.) * DY - GAP
}
pub fn size(t: &mut Layout, forced_width: Option<f32>) {
    let w = forced_width.unwrap_or_else(|| span(t.w, DX) as f32 * DX - GAP);
    let h = round_height(if t.content > 0. {
        t.h.min(t.content)
    } else {
        t.h
    });
    let ratio = w / t.w;
    // A flat viewport always ends between complete rows. Otherwise a height
    // rounded to fit the shared grid can accidentally expose half of a new row.
    let flat = t.sections.is_empty() && !t.slots.is_empty();
    if flat {
        let first = t.slots[0].b;
        let old = first.h;
        let available = h - t.body - 4.;
        let rows = t
            .slots
            .iter()
            .map(|v| ((v.b.y - first.y) / old).round() as usize + 1)
            .max()
            .unwrap_or(1);
        let visible = if t.content <= h {
            rows
        } else {
            (((t.h - t.body - 4.) / old).round() as usize).clamp(1, rows)
        };
        let pitch = (available / visible as f32 * 2.).floor() / 2.;
        for v in &mut t.slots {
            let row = ((v.b.y - first.y) / old).round();
            v.b.y = t.body + row * pitch;
            v.b.h = pitch;
        }
        t.content = h + (rows - visible) as f32 * pitch;
    }
    let dy = if flat || t.content == 0. || t.content > h {
        0.
    } else {
        ((h - t.content) / 2.).floor()
    };
    let arrange = |r: &mut Rect| {
        let align = |v: f32| (v * 2.).round() / 2.;
        let end = align(r.right() * ratio);
        r.x = align(r.x * ratio);
        r.w = end - r.x;
        r.y += dy;
    };
    for tile in &mut t.slots {
        arrange(&mut tile.b)
    }
    for (_, a) in &mut t.sections {
        arrange(a)
    }
    t.w = w;
    t.h = h;
    if t.content > 0. && t.content <= h {
        t.content = h;
    }
}
