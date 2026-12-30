//! Application ordering is local to the scene and never changes a shortcut on disk.
use super::{
    data::{Choices, Group},
    layout::Layout,
    paint::Part,
};

pub(super) fn section(l: &Layout, at: (f32, f32), scroll: f32) -> Option<usize> {
    l.sections
        .iter()
        .position(|(_, b)| b.has((at.0, at.1 + scroll)))
}
pub(super) fn inside(l: &Layout, at: (f32, f32)) -> bool {
    at.0 >= 0.
        && at.0 < l.w - if l.scrolling() { 10. } else { 0. }
        && at.1 >= l.body
        && at.1 < l.h - 3.
}

// Preserve the relative slots of temporarily hidden apps when reordering the visible ones.
fn remember(order: &mut Vec<String>, visible: Vec<String>) {
    let mut next = visible.iter();
    for slot in order.iter_mut() {
        if visible.contains(slot)
            && let Some(id) = next.next()
        {
            slot.clone_from(id);
        }
    }
    order.extend(next.cloned());
}
pub(super) fn apply(
    view: &mut Choices,
    g: &Group,
    l: &Layout,
    scroll: f32,
    source: Part,
    at: (f32, f32),
) -> bool {
    if g.files || g.control() || !inside(l, at) {
        return false;
    }
    let area = section(l, at, scroll);
    let mut titles = l
        .sections
        .iter()
        .map(|(n, _)| n.clone())
        .collect::<Vec<_>>();
    match source {
        Part::Section(n) => {
            let Some(target) = area else { return false };
            if n == target || n >= titles.len() {
                return false;
            }
            let name = titles.remove(n);
            titles.insert(target, name);
        }
        Part::Icon(n) => {
            let Some(tile) = l.slots.iter().find(|t| t.i == n) else {
                return false;
            };
            let old = section(l, (tile.b.cx(), tile.b.cy()), 0.);
            let target = l.hit(at, scroll);
            if target == Some(n) {
                return false;
            }
            let mut ids = g.items.iter().map(|v| v.id.clone()).collect::<Vec<_>>();
            let id = ids.remove(n);
            // Drop on a tile to take its place, or in open space to append.
            let dest = target.map_or(ids.len(), |i| if old != area && n < i { i - 1 } else { i });
            if old != area {
                let name = area.map_or_else(String::new, |i| titles[i].clone());
                view.subgroups
                    .entry(g.name.clone())
                    .or_default()
                    .insert(id.clone(), name);
            } else if n == dest {
                return false;
            }
            ids.insert(dest, id);
            remember(view.icon_order.entry(g.name.clone()).or_default(), ids);
        }
        _ => return false,
    }
    if !titles.is_empty() {
        remember(
            view.section_order.entry(g.name.clone()).or_default(),
            titles,
        );
    }
    true
}
