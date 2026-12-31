//! One list for the entire scene. Disclosure and selection are independent.
use super::*;
use crate::desktop::paint::badge;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Row {
    Heading(usize),
    App(usize, bool),
}
struct Band {
    title: String,
    key: String,
    ids: Vec<usize>,
    nested: bool,
    open: bool,
    selected: usize,
}
#[derive(Default)]
pub(super) struct Tree {
    bands: Vec<Band>,
    rows: Vec<Row>,
    pub(super) matches: Vec<usize>,
}
const TOP: f32 = 143.;
fn capacity(h: f32) -> usize {
    ((h - TOP - 78.) / 37.).floor().max(1.) as usize
}
impl Manager {
    pub(super) fn checked(&self, i: usize) -> bool {
        let app = &self.lib.apps[i];
        self.lib.show(&self.p, app)
            && !self
                .p
                .view()
                .hidden
                .contains(self.lib.category(&self.p, app))
    }
    fn filtered(&self) -> bool {
        self.scope != 0 || !self.query.trim().is_empty()
    }
    pub(super) fn reset_filter(&mut self) {
        self.offset = 0;
        self.filtered_open.clear();
    }
    fn state_mut(&mut self) -> &mut BTreeMap<String, bool> {
        if self.filtered() {
            &mut self.filtered_open
        } else {
            &mut self.p.view_mut().picker_open
        }
    }
    pub(super) fn sub<'a>(&'a self, a: &'a App) -> &'a str {
        let cat = self.lib.category(&self.p, a);
        self.p
            .view()
            .subgroups
            .get(cat)
            .and_then(|s| s.get(&a.id))
            .map_or_else(
                || {
                    if cat == a.category {
                        a.sub.as_str()
                    } else {
                        ""
                    }
                },
                String::as_str,
            )
    }
    pub(super) fn tree(&self) -> Tree {
        let mut out = Tree::default();
        let view = self.p.view();
        let snapshot = self
            .base
            .views
            .iter()
            .find(|v| v.key == view.key)
            .unwrap_or(view);
        let query = self.query.trim().to_lowercase();
        let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
        for (i, a) in self.lib.apps.iter().enumerate() {
            // Keep the scope stable until Apply so a click never shifts the next checkbox.
            let shown = self.lib.show_in(snapshot, a)
                && !snapshot.hidden.contains(self.lib.category(&self.base, a));
            let included = match self.scope {
                0 => true,
                1 => shown,
                2 => a.pending && !self.base.reviewed.contains(&a.id),
                3 => !shown,
                5 => self.lib.category(&self.p, a) == "待分类",
                4 => self.lib.steam.games.contains(&a.id),
                _ => false,
            };
            if !included {
                continue;
            }
            let name = self.lib.category(&self.p, a);
            if query.is_empty()
                || [name, a.title.as_str(), self.sub(a)]
                    .iter()
                    .any(|s| s.to_lowercase().contains(&query))
            {
                by_name.entry(name).or_default().push(i);
            }
        }
        let mut ordered = by_name.into_iter().collect::<Vec<_>>();
        ordered.sort_by_key(|(name, _)| {
            APP_GROUPS
                .iter()
                .position(|n| n == name)
                .unwrap_or(usize::MAX)
        });
        let single = ordered.len() == 1;
        let open_map = if self.filtered() {
            &self.filtered_open
        } else {
            &view.picker_open
        };
        for (name, mut ids) in ordered {
            ids.sort_by_key(|&i| &self.lib.apps[i].title);
            let root = out.bands.len();
            let open = open_map
                .get(name)
                .copied()
                .unwrap_or(single || self.filtered());
            out.rows.push(Row::Heading(root));
            out.matches.extend_from_slice(&ids);
            let mut parts: BTreeMap<String, Vec<usize>> = BTreeMap::new();
            for (pos, &i) in ids.iter().enumerate() {
                let title = self.sub(&self.lib.apps[i]);
                let key = if title == "其他" { "" } else { title };
                parts.entry(key.to_owned()).or_default().push(pos);
            }
            if !self.filtered()
                && let Some(custom) = view.named.get(name)
            {
                for title in custom {
                    parts.entry(title.clone()).or_default();
                }
            }
            // Manual groups stay reachable even before they have two displayed members.
            let mut parts = parts.into_iter().collect::<Vec<_>>();
            let limit = ids.len() >= 6
                && parts
                    .iter()
                    .filter(|(t, v)| !t.is_empty() && v.len() >= 2)
                    .count()
                    >= 2;
            let mut loose = Vec::new();
            parts.retain(|(t, v)| {
                let keep = !t.is_empty()
                    && ((limit && v.len() >= 2)
                        || view.named.get(name).is_some_and(|set| set.contains(t)));
                if !keep {
                    loose.extend_from_slice(v);
                }
                keep
            });
            parts.sort_by_key(|(t, v)| {
                (
                    view.section_order
                        .get(name)
                        .and_then(|o| o.iter().position(|x| x == t))
                        .unwrap_or(usize::MAX),
                    std::cmp::Reverse(v.len()),
                )
            });
            loose.sort_unstable();
            if !loose.is_empty() {
                parts.push((String::new(), loose));
            }
            out.bands.push(Band {
                title: name.to_owned(),
                key: name.to_owned(),
                nested: false,
                open,
                selected: ids.iter().filter(|&&i| self.checked(i)).count(),
                ids: ids.clone(),
            });
            for (label, positions) in parts {
                let nested = !label.is_empty();
                let members = positions.into_iter().map(|j| ids[j]).collect::<Vec<_>>();
                if nested {
                    let key = format!("{name}/{label}");
                    let child_open = open_map.get(&key).copied().unwrap_or(true);
                    if open {
                        out.rows.push(Row::Heading(out.bands.len()));
                    }
                    out.bands.push(Band {
                        title: label,
                        key,
                        nested,
                        open: child_open,
                        selected: members.iter().filter(|&&i| self.checked(i)).count(),
                        ids: members.clone(),
                    });
                    if !child_open {
                        continue;
                    }
                }
                if open {
                    out.rows
                        .extend(members.into_iter().map(|i| Row::App(i, nested)));
                }
            }
        }
        out
    }
    pub(super) fn section_action(&mut self, cmd: Cmd, h: f32) {
        let t = self.tree();
        match cmd {
            Cmd::Expand(open) => {
                let state = self.state_mut();
                for b in t.bands {
                    state.insert(b.key, open);
                }
                self.offset = 0;
            }
            Cmd::Fold(n) => {
                let Some(b) = t.bands.get(n) else { return };
                let max = t.rows.len().saturating_sub(capacity(h));
                self.offset = self.offset.min(max);
                self.state_mut().insert(b.key.clone(), !b.open);
                let updated = self.tree();
                if !b.open
                    && let Some(pos) = updated.rows.iter().position(|row| *row == Row::Heading(n))
                {
                    self.offset = self
                        .offset
                        .max(pos.saturating_sub(capacity(h).saturating_sub(4)));
                }
                self.offset = self
                    .offset
                    .min(updated.rows.len().saturating_sub(capacity(h)));
            }
            Cmd::GroupCheck(n) => {
                if let Some(b) = t.bands.get(n) {
                    let on = b.selected != b.ids.len();
                    for &i in &b.ids {
                        self.set(i, on);
                    }
                }
            }
            _ => {}
        }
    }
    pub(super) fn heading(&self, n: usize) -> Option<(String, String)> {
        self.tree().bands.get(n).map(|b| {
            (
                b.key.split('/').next().unwrap_or("").into(),
                b.title.clone(),
            )
        })
    }
    fn target(
        &self,
        t: &Tree,
        i: usize,
        pt: (f32, f32),
        h: f32,
        w: f32,
    ) -> Option<(usize, String)> {
        if pt.0 < RAIL + 28. || pt.0 >= w - 41. || pt.1 < TOP || pt.1 >= h - 73. {
            return None;
        }
        let cap = capacity(h);
        let j = ((pt.1 - TOP) * cap as f32 / (h - TOP - 73.)) as usize;
        let at = self.offset.min(t.rows.len().saturating_sub(cap)) + j;
        let cat = self.lib.category(&self.p, self.lib.apps.get(i)?);
        let title = match *t.rows.get(at)? {
            Row::Heading(n) => {
                let b = &t.bands[n];
                if b.key.split('/').next() != Some(cat) {
                    return None;
                }
                if b.nested {
                    b.title.clone()
                } else {
                    String::new()
                }
            }
            Row::App(k, _) => {
                if k == i || self.lib.category(&self.p, &self.lib.apps[k]) != cat {
                    return None;
                }
                let title = self.sub(&self.lib.apps[k]);
                if title == "其他" {
                    String::new()
                } else {
                    title.to_owned()
                }
            }
        };
        Some((j, title))
    }
    pub fn drop_at(&mut self, i: usize, pt: (f32, f32), h: f32, w: f32) -> bool {
        if let Some((_, name)) = self.target(&self.tree(), i, pt, h, w) {
            self.assign_sub(i, Some(name));
            self.reveal_member(i, h);
            true
        } else {
            false
        }
    }
    pub(super) fn reveal_member(&mut self, i: usize, h: f32) {
        let rows = self.tree().rows;
        if let Some(pos) = rows.iter().position(|v| matches!(v,Row::App(n,_) if *n==i)) {
            self.offset = self
                .offset
                .min(pos)
                .max((pos + 1).saturating_sub(capacity(h)))
                .min(rows.len().saturating_sub(capacity(h)));
        }
    }
    fn step(&mut self, forward: bool, amount: usize, h: f32) {
        if self.preview.is_some() {
            return;
        }
        if self.popup.is_some() {
            self.turn_popup(forward);
            return;
        }
        if self.extra == Some(Cmd::Files) {
            self.file_scroll(forward, amount, h);
            return;
        }
        if self.extra == Some(Cmd::Portable) {
            self.source_scroll(forward, amount, h);
            return;
        }
        if self.extra.is_some() || self.replace.is_some() {
            return;
        }
        if self.panel.visible {
            self.panel.page(forward, self.p.views.len());
            return;
        }
        let max = self.tree().rows.len().saturating_sub(capacity(h));
        let start = self.offset.min(max);
        self.offset = if forward {
            (start + amount).min(max)
        } else {
            start.saturating_sub(amount)
        };
    }
    pub fn page(&mut self, forward: bool, h: f32) {
        self.step(forward, capacity(h).saturating_sub(1).max(1), h)
    }
    pub fn wheel(&mut self, delta: i16, h: f32) {
        if self.popup.is_some() {
            self.turn_popup(delta < 0);
            return;
        }
        if delta != 0 {
            self.step(
                delta < 0,
                (delta.unsigned_abs() as usize).div_ceil(120) * 3,
                h,
            );
        }
    }
    pub fn grab(&mut self, area: Rect, y: f32, h: f32) -> f32 {
        let handle = thumb(area, self.tree().rows.len(), capacity(h), self.offset);
        if y >= handle.y && y <= handle.bottom() {
            return y - handle.y;
        }
        self.seek(area, y, handle.h / 2., h);
        handle.h / 2.
    }
    pub fn seek(&mut self, area: Rect, y: f32, grab: f32, h: f32) {
        let total = self.tree().rows.len();
        let cap = capacity(h);
        let handle = thumb(area, total, cap, self.offset);
        let pos = ((y - area.y - grab) / (area.h - handle.h).max(1.)).clamp(0., 1.);
        self.offset = (pos * total.saturating_sub(cap) as f32).round() as usize;
    }
}
fn thumb(track: Rect, total: usize, cap: usize, offset: usize) -> Rect {
    let max = total.saturating_sub(cap);
    let size = (track.h * cap as f32 / total.max(1) as f32).clamp(28., track.h);
    let y = track.y + (track.h - size) * offset.min(max) as f32 / max.max(1) as f32;
    r(track.cx() - 2.5, y, 5., size)
}
pub(super) fn check(p: &Painter, x: f32, y: f32, n: usize, count: usize) {
    let b = r(x, y - 8.5, 17., 17.);
    if n == 0 {
        p.fill(b, 4., WHITE, 1.);
        p.stroke(b, 4., 0x9eb4cb, 1., 1.2);
    } else {
        p.fill(b, 4., BLUE, 1.);
        if n == count {
            p.polyline(
                &[(x + 3.5, y), (x + 7., y + 3.5), (x + 13.5, y - 4.)],
                WHITE,
                1.8,
            );
        } else {
            p.line(x + 4., y, x + 13., y, WHITE, 2.);
        }
    }
}

pub(super) fn draw(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32) {
    let p = ui.p;
    let t = m.tree();
    let cap = capacity(h);
    let total = t.rows.len();
    let first = m.offset.min(total.saturating_sub(cap));
    let groups = t.bands.iter().filter(|b| !b.nested).count();
    let selected = t.matches.iter().filter(|&&i| m.checked(i)).count();
    let summary = if m.filtered() {
        format!(
            "{groups} 个分类    匹配 {} 项    已选 {selected} 项",
            t.matches.len()
        )
    } else {
        format!("{groups} 个分类    共 {} 项", t.matches.len())
    };
    p.text(
        &summary,
        r(24., 101., w - 284., 32.),
        12.,
        MUTED,
        false,
        false,
    );
    ui.button(
        r(w - 378., 102., 92., 30.),
        Cmd::Tool(Tool::Add),
        "添加应用",
        0,
    );
    ui.button(
        r(w - 282., 102., 76., 30.),
        Cmd::Tool(Tool::Scan),
        "重扫",
        0,
    );
    ui.button(
        r(w - 201., 102., 86., 30.),
        Cmd::Expand(true),
        "全部展开",
        0,
    );
    ui.button(
        r(w - 109., 102., 87., 30.),
        Cmd::Expand(false),
        "全部收起",
        0,
    );
    let strip = r(22., TOP - 5., w - 44., h - TOP - 68.);
    p.fill(strip, 10., WHITE, 1.);
    p.stroke(strip, 10., 0xdfe7f1, 1., 1.);
    let pitch = (strip.h - 10.) / cap as f32;
    let end = w - 41.;
    if total == 0 {
        p.text("没有符合条件的应用", strip, 14., MUTED, false, true);
    }
    for (j, row) in t.rows.iter().skip(first).take(cap).enumerate() {
        let y = TOP + pitch * j as f32;
        let cy = y + pitch / 2.;
        let b = r(28., y + 1., end - 28., pitch - 2.);
        match *row {
            Row::Heading(n) => {
                let band = &t.bands[n];
                let indent = if band.nested { 26. } else { 0. };
                let fold = Action::Apps(Cmd::Fold(n));
                let choose = Action::Apps(Cmd::GroupCheck(n));
                let hot = ui.s.hover == Some(fold) || ui.s.hover == Some(choose);
                let color = match (band.nested, hot) {
                    (true, false) => 0xf5f8fc,
                    (true, true) => 0xeaf1fc,
                    (false, true) => 0xddeaff,
                    _ => 0xeaf1fa,
                };
                let start = b.x + indent;
                p.fill(r(start, b.y, b.w - indent, b.h), 7., color, 1.);
                let arrow = start + 16.;
                if band.open {
                    p.polyline(
                        &[
                            (arrow - 4., cy - 2.),
                            (arrow, cy + 2.),
                            (arrow + 4., cy - 2.),
                        ],
                        MUTED,
                        1.55,
                    );
                } else {
                    p.polyline(
                        &[
                            (arrow - 2., cy - 4.),
                            (arrow + 2., cy),
                            (arrow - 2., cy + 4.),
                        ],
                        MUTED,
                        1.55,
                    );
                }
                let title_x = if band.nested {
                    p.disk(start + 38., cy, 3.5, 0x6197dc, 1.);
                    start + 50.
                } else {
                    badge(p, &band.title, r(start + 32., cy - 11., 22., 22.), false);
                    start + 64.
                };
                if !band.nested {
                    ui.button(
                        r(end - 341., cy - 13., 94., 26.),
                        Cmd::Tool(Tool::NewGroup(n)),
                        "＋ 新建小组",
                        0,
                    );
                }
                p.text(
                    &band.title,
                    r(
                        title_x,
                        y,
                        end - title_x - if band.nested { 252. } else { 348. },
                        pitch,
                    ),
                    if band.nested { 12.8 } else { 14. },
                    INK,
                    true,
                    false,
                );
                let count = format!("已选 {} / {}", band.selected, band.ids.len());
                p.text(
                    &count,
                    r(end - 239., y, 112., pitch),
                    12.,
                    MUTED,
                    false,
                    true,
                );
                let split = end - 114.;
                p.line(split, cy - 9., split, cy + 9., 0xccd9ea, 1.);
                if band.ids.is_empty() {
                    ui.h.push((fold, r(start, y, split - start, pitch)));
                    ui.button(
                        r(split + 7., cy - 13., 98., 26.),
                        Cmd::Tool(Tool::RemoveGroup(n)),
                        "移除空组",
                        0,
                    );
                    continue;
                }
                let label = if band.selected == band.ids.len() {
                    "取消全选"
                } else if m.filtered() {
                    "全选匹配"
                } else {
                    "全选本组"
                };
                check(p, split + 13., cy, band.selected, band.ids.len());
                p.text(label, r(split + 39., y, 74., pitch), 12., BLUE, true, false);
                ui.h.push((
                    fold,
                    r(
                        start,
                        y,
                        if band.nested { split } else { end - 343. } - start,
                        pitch,
                    ),
                ));
                ui.h.push((choose, r(split, y, end - split, pitch)));
            }
            Row::App(i, nested) => {
                let a = &m.lib.apps[i];
                let active = m.checked(i);
                let pending = a.pending && !m.p.reviewed.contains(&a.id);
                let action = Action::Apps(Cmd::Toggle(i));
                let left = if nested { 86. } else { 60. };
                if ui.s.hover == Some(action) {
                    p.fill(b, 6., 0xf0f6ff, 1.);
                }
                let main = end - 114.;
                let right = main - 132.;
                for dx in [0., 4.] {
                    for dy in [-4., 0., 4.] {
                        p.disk(left - 18. + dx, cy + dy, 1.1, 0x889eb7, 1.);
                    }
                }
                let sub = m.sub(a);
                let label = if sub.is_empty() || sub == "其他" {
                    "选择小组".into()
                } else {
                    format!("{sub}  ⌄")
                };
                ui.button(
                    r(right, cy - 13., 126., 26.),
                    Cmd::Tool(Tool::Sub(i)),
                    &label,
                    1,
                );
                ui.h.push((
                    action,
                    r(
                        29.,
                        y,
                        if pending { right - 120. } else { right - 30. },
                        pitch,
                    ),
                ));
                check(p, left, cy, usize::from(active), 1);
                let area = r(left + 31., cy - 12., 24., 24.);
                if !m.cache.borrow_mut().image(p, &a.path, area) {
                    p.fill(area, 6., 0xe3f0fc, 1.);
                    p.text(
                        &a.title.chars().take(1).collect::<String>(),
                        area,
                        12.,
                        BLUE,
                        true,
                        true,
                    );
                }
                let label = left + 68.;
                p.text(
                    &a.title,
                    r(
                        label,
                        y,
                        right - label - if pending { 100. } else { 12. },
                        pitch,
                    ),
                    13.,
                    INK,
                    false,
                    false,
                );
                if pending {
                    ui.button(
                        r(right - 89., cy - 13., 82., 26.),
                        Cmd::Dismiss(i),
                        "暂不展示",
                        0,
                    );
                }
                let cat = m.lib.category(&m.p, a);
                let caption = if cat == "待分类" {
                    "选择分类".to_owned()
                } else {
                    format!("{cat}  ⌄")
                };
                ui.button(
                    r(main, cy - 13., 110., 26.),
                    Cmd::Category(i),
                    &caption,
                    u8::from(pending),
                );
            }
        }
    }
    if let Some(crate::layout::Drag::Member(i, _, _, pt, true)) = ui.s.drag {
        let real = (pt.0 - RAIL, pt.1);
        if let Some((j, target)) = m.target(&t, i, pt, h, w + RAIL) {
            let b = r(28., TOP + pitch * j as f32 + 1., end - 28., pitch - 2.);
            p.fill(b, 6., BLUE, 0.09);
            p.stroke(b.pad(1.), 6., BLUE, 1., 1.6);
            let caption = if target.is_empty() {
                "移出小组".to_owned()
            } else {
                format!("移入 · {target}")
            };
            p.fill(r(end - 214., b.y + 3., 202., b.h - 6.), 5., BLUE, 1.);
            p.text(
                &caption,
                r(end - 214., b.y, 202., b.h),
                12.,
                WHITE,
                true,
                true,
            );
        }
        let chip = r(
            (real.0 - 68.).clamp(12., w - 164.),
            (real.1 - 40.).clamp(2., h - 33.),
            152.,
            30.,
        );
        p.fill(chip, 7., INK, 0.94);
        p.text(&m.lib.apps[i].title, chip.pad(3.), 12., WHITE, true, true);
    }
    if total > cap {
        let track = r(end + 1., TOP + 2., 16., strip.h - 14.);
        let handle = thumb(track, total, cap, first);
        p.fill(
            handle,
            2.5,
            if ui.s.hover == Some(Action::Apps(Cmd::Scroll)) {
                BLUE
            } else {
                0xa8bdd6
            },
            1.,
        );
        ui.h.push((Action::Apps(Cmd::Scroll), track));
    }
    let y = h - 56.;
    ui.button(r(w - 293., y, 94., 35.), Cmd::Preview, "预览布局", 0);
    if !t.matches.is_empty() {
        let all = if m.filtered() {
            "全选匹配项".to_string()
        } else {
            format!("全选 {} 项", t.matches.len())
        };
        ui.button(r(22., y, 103., 35.), Cmd::All(true), &all, 0);
        ui.button(
            r(133., y, 102., 35.),
            Cmd::All(false),
            if m.filtered() {
                "取消匹配项"
            } else {
                "取消全部勾选"
            },
            0,
        );
        if m.scope == 2 {
            ui.button(r(243., y, 94., 35.), Cmd::Smart, "智能勾选", 1);
        }
    }
    ui.button(
        r(w - 190., y, 168., 35.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已应用"
        } else {
            "应用到桌面"
        },
        2,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
    fn example(test: impl FnOnce(&mut Manager)) {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        test(&mut Manager::picker_example().unwrap());
        unsafe {
            CoUninitialize();
        }
    }
    fn id(m: &Manager, title: &str) -> usize {
        m.lib.apps.iter().position(|a| a.title == title).unwrap()
    }
    fn band(m: &Manager, key: &str) -> usize {
        m.tree().bands.iter().position(|b| b.key == key).unwrap()
    }
    #[test]
    fn nested_selection_and_disclosure_are_independent() {
        example(|m| {
            let office = band(m, "日常办公/Office");
            let root = band(m, "日常办公");
            let sample = m.p.clone();
            m.section_action(Cmd::Fold(office), 470.);
            assert!(m.tree().rows.contains(&Row::App(id(m, "Word"), true)));
            m.section_action(Cmd::Fold(root), 470.);
            assert_eq!(sample.view().visibility, m.p.view().visibility);
            assert!(!m.tree().rows.contains(&Row::Heading(office)));
            m.section_action(Cmd::GroupCheck(office), 470.);
            assert_eq!(m.tree().bands[root].selected, 8);
            assert!(m.checked(id(m, "Notion")));
            m.section_action(Cmd::GroupCheck(root), 470.);
            assert_eq!(m.tree().bands[root].selected, 9);
            m.section_action(Cmd::GroupCheck(root), 470.);
            assert_eq!(m.tree().bands[root].selected, 0);
            assert!(m.checked(id(m, "微信")));
            let saved = m.combine(m.base.clone()).unwrap();
            let restored: Prefs =
                serde_json::from_str(&serde_json::to_string(&saved).unwrap()).unwrap();
            assert_eq!(restored.view().picker_open.get("日常办公"), Some(&false));
            assert_eq!(restored.views[1], sample.views[1]);
        });
    }
    #[test]
    fn filtered_selection_and_clear_never_touch_other_apps_or_fold_state() {
        example(|m| {
            let saved = m.p.view().picker_open.clone();
            m.query = "Outlook".into();
            assert_eq!(m.tree().matches, vec![id(m, "Outlook")]);
            assert!(m.tree().rows.contains(&Row::App(id(m, "Outlook"), false)));
            m.section_action(Cmd::GroupCheck(0), 470.);
            assert!(m.checked(id(m, "Outlook")));
            assert!(!m.checked(id(m, "Visio")));
            m.section_action(Cmd::Expand(false), 470.);
            m.work(Cmd::Clear, 470., &Default::default()).unwrap();
            assert_eq!(saved, m.p.view().picker_open);
            assert!(!m.tree().bands[band(m, "日常办公/Office")].open);
        });
    }
    #[test]
    fn scroll_reaches_every_app_and_reclassification_rebuilds_sections() {
        example(|m| {
            m.section_action(Cmd::Expand(true), 470.);
            let all = m.tree();
            let mut ids = all
                .rows
                .iter()
                .filter_map(|r| {
                    if let Row::App(i, _) = r {
                        Some(*i)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            ids.sort();
            assert_eq!(ids, (0..m.lib.apps.len()).collect::<Vec<_>>());
            m.seek(r(0., TOP, 16., 240.), 540., 1., 470.);
            assert_eq!(m.offset + capacity(470.), all.rows.len());
            m.section_action(Cmd::Expand(false), 470.);
            assert_eq!(m.offset, 0);
            let i = id(m, "Notion");
            m.replace = Some(i);
            m.work(Cmd::Choice(2), 470., &Default::default()).unwrap();
            assert!(m.tree().bands[band(m, "文献与写作")].ids.contains(&i));
            assert!(!m.tree().bands[band(m, "日常办公")].ids.contains(&i));
            assert_eq!(m.sub(&m.lib.apps[i]), "");
        });
    }
    #[test]
    fn desktop_subgroups_and_hidden_groups_are_respected() {
        example(|m| {
            m.p.view_mut()
                .subgroups
                .entry("日常办公".into())
                .or_default()
                .insert("Word".into(), "文档与协作".into());
            m.p.view_mut().hidden.insert("日常办公".into());
            m.base = m.p.clone();
            let idx = band(m, "日常办公/文档与协作");
            assert!(m.tree().bands[idx].ids.contains(&id(m, "Word")));
            assert_eq!(m.tree().bands[idx].selected, 0);
            m.section_action(Cmd::GroupCheck(idx), 600.);
            assert!(
                !m.combine(m.base.clone())
                    .unwrap()
                    .view()
                    .hidden
                    .contains("日常办公")
            );
            assert!(!m.checked(id(m, "Excel")));
        });
    }
}

#[cfg(test)]
mod member_tests {
    use super::*;
    use windows::Win32::System::Com::*;
    #[test]
    fn conversation_to_agent_drag_save_and_restore() {
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        {
            let mut m = Manager::picker_example().unwrap();
            let i = m
                .lib
                .apps
                .iter()
                .position(|a| a.title == "ChatGPT")
                .unwrap();
            m.section_action(Cmd::Expand(true), 650.);
            let t = m.tree();
            let agent = t
                .bands
                .iter()
                .position(|b| b.title == "Agent 平台")
                .unwrap();
            let pos = t
                .rows
                .iter()
                .position(|r| *r == Row::Heading(agent))
                .unwrap();
            let cap = capacity(650.);
            m.offset = pos.min(t.rows.len() - cap);
            let y = TOP + (pos - m.offset) as f32 * ((650. - TOP - 73.) / cap as f32) + 10.;
            assert!(!m.drop_at(i, (0., y), 650., 1144.));
            assert!(m.drop_at(i, (RAIL + 140., y), 650., 1144.));
            let merged = m.combine(m.base.clone()).unwrap();
            assert_eq!(merged.view().subgroups["AI 助手"]["ChatGPT"], "Agent 平台");
            assert_eq!(merged.view().visibility, m.base.view().visibility);
            assert_eq!(merged.views[1], m.base.views[1]);
            m.tool(Tool::Sub(i)).unwrap();
            for c in "研究助手\r".chars() {
                m.key(c);
            }
            assert_eq!(m.sub(&m.lib.apps[i]), "研究助手");
            assert!(m.names("AI 助手").contains(&"研究助手".to_owned()));
            m.assign_sub(i, None);
            assert_eq!(m.sub(&m.lib.apps[i]), m.lib.apps[i].sub);
        }
        unsafe {
            CoUninitialize();
        }
    }
}
