//! A read-only library browser. Entries are display records, not launch targets.
use crate::graphics::Painter;
use crate::layout::{Action, Metric, Rect, State, r};
use crate::view::Hits;
use griddesk_preview::{Catalog, DEFAULT_SOURCES, Entry, Kind, Source, scan};
use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};
const INK: u32 = 0x172943;
const MID: u32 = 0x526784;
const BLUE: u32 = 0x235eb7;
const WHITE: u32 = 0xffffff;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Open,
    Back,
    Refresh,
    Switch,
    Filter(Option<Source>),
    Group(usize),
    Offset(usize),
    GroupOffset(usize),
    Inspect(usize),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Home,
    Pictures,
    Plan,
    Demo,
}
#[derive(Debug)]
struct Group {
    title: String,
    kind: Kind,
    items: Vec<usize>,
}
#[derive(Clone, Debug)]
pub struct Board {
    pub origin: Origin,
    cat: Rc<Catalog>,
    filter: Option<Source>,
    groups: Rc<Vec<Group>>,
    shared: Rc<BTreeSet<String>>,
    group: usize,
    offset: usize,
    group_offset: usize,
    chosen: Option<usize>,
    error: Option<String>,
}
impl Board {
    pub fn new(cat: Catalog, origin: Origin) -> Self {
        let mut b = Self {
            origin,
            shared: Rc::new(cat.repeated_names()),
            cat: Rc::new(cat),
            filter: None,
            groups: Rc::default(),
            group: 0,
            offset: 0,
            group_offset: 0,
            chosen: None,
            error: None,
        };
        b.rebuild();
        b
    }
    pub fn load(origin: Origin) -> Self {
        let src = if origin == Origin::Pictures {
            &[Source::Pictures][..]
        } else {
            &DEFAULT_SOURCES
        };
        match scan::roots(src) {
            Ok(cat) => Self::new(cat, origin),
            Err(message) => {
                let mut b = Self::new(Catalog::new(src.to_vec(), false), origin);
                b.error = Some(message);
                b
            }
        }
    }
    fn group(&self) -> Option<&Group> {
        self.groups.get(self.group)
    }
    fn rebuild(&mut self) {
        let prev = self.group().map(|g| g.title.clone());
        let mut rows = BTreeMap::new();
        for (i, e) in self.cat.items.iter().enumerate() {
            if self.filter.is_some_and(|src| src != e.source) {
                continue;
            }
            let g = rows.entry(e.group.clone()).or_insert_with(|| Group {
                kind: e.kind,
                title: e.group.clone(),
                items: vec![],
            });
            if g.kind != e.kind {
                g.kind = Kind::Other;
            }
            g.items.push(i);
        }
        let mut groups = rows.into_values().collect::<Vec<_>>();
        groups.sort_by_key(|g| (g.title == g.kind.label(), g.kind));
        self.group = groups
            .iter()
            .position(|g| Some(&g.title) == prev.as_ref())
            .unwrap_or(0);
        self.groups = Rc::new(groups);
        self.offset = 0;
        self.group_offset = self.group;
        self.chosen = None;
    }
    fn update(&mut self, cmd: Cmd) {
        match cmd {
            Cmd::Filter(filter) => {
                self.filter = filter;
                self.rebuild();
            }
            Cmd::Group(i) if i < self.groups.len() => {
                self.group = i;
                self.group_offset = i;
                self.offset = 0;
                self.chosen = None;
            }
            Cmd::Offset(i) if self.group().is_some_and(|g| i < g.items.len()) => {
                self.offset = i;
                self.chosen = None;
            }
            Cmd::GroupOffset(i) if i < self.groups.len() => self.group_offset = i,
            Cmd::Inspect(i) if self.group().is_some_and(|g| g.items.contains(&i)) => {
                self.chosen = if self.chosen == Some(i) {
                    None
                } else {
                    Some(i)
                }
            }
            Cmd::Refresh if matches!(self.origin, Origin::Home | Origin::Pictures) => {
                let mut next = Board::load(self.origin);
                let old = self.group().map(|g| &g.title);
                if let Some(src) = self.filter {
                    next.update(Cmd::Filter(Some(src)));
                }
                if let Some(i) = next.groups.iter().position(|g| Some(&g.title) == old) {
                    next.update(Cmd::Group(i));
                }
                *self = next;
            }
            Cmd::Switch if matches!(self.origin, Origin::Home | Origin::Pictures) => {
                *self = Board::load(if self.origin == Origin::Home {
                    Origin::Pictures
                } else {
                    Origin::Home
                });
            }
            _ => {}
        }
    }
    pub fn failed(&self) -> bool {
        self.error.is_some()
    }
    pub fn clear_selection(&mut self) {
        self.chosen = None
    }
    pub fn has_selection(&self) -> bool {
        self.chosen.is_some()
    }
}
pub fn act(s: &mut State, cmd: Cmd) {
    match cmd {
        Cmd::Open => {
            if s.board.is_none() {
                s.board = Some(Board::load(Origin::Home));
            }
            s.browsing = true;
        }
        Cmd::Back => {
            s.browsing = false;
            if s.manager.is_some() {
                crate::desktop::manager::handle(s, crate::desktop::manager::Cmd::Open);
            }
        }
        _ => {
            if let Some(b) = s.board.as_mut() {
                b.update(cmd)
            }
        }
    }
    s.hover = None;
    s.focus = None;
    s.drag = None;
    s.menu = false;
}
fn capacity(canvas: Rect) -> (usize, usize) {
    let cols = (((canvas.w - 68.) / 110.).floor() as usize).clamp(3, 8);
    let rows = (((canvas.h - 204.) / 104.).floor() as usize).clamp(2, 8);
    (cols, rows)
}
fn source_width(w: f32, tab_count: usize) -> f32 {
    ((w - 178.) / tab_count as f32).min(95.).floor()
}
fn group_count(h: f32) -> usize {
    (((h - 160.) / 40.).floor() as usize).max(4)
}
fn range(offset: usize, count: usize, capacity: usize) -> std::ops::Range<usize> {
    let i = offset.min(count.saturating_sub(1)) / capacity * capacity;
    i..(i + capacity).min(count)
}
pub fn scroll(s: &mut State, canvas: Rect, side: bool, forward: bool) -> bool {
    let Some(b) = s.board.as_ref() else {
        return false;
    };
    let (cols, rows) = capacity(canvas);
    let (pos, len, cap) = if side {
        (b.group_offset, b.groups.len(), group_count(canvas.h))
    } else {
        (
            b.offset,
            b.group().map_or(0, |g| g.items.len()),
            cols * rows,
        )
    };
    let current = range(pos, len, cap);
    let next = if forward {
        current.end
    } else {
        current.start.saturating_sub(cap)
    };
    if next >= len || next == current.start {
        return false;
    }
    act(
        s,
        if side {
            Cmd::GroupOffset(next)
        } else {
            Cmd::Offset(next)
        },
    );
    true
}
fn button(p: &Painter, s: &State, h: &mut Hits, a: Rect, label: &str, cmd: Cmd, selected: bool) {
    let ac = Action::Board(cmd);
    if selected {
        p.fill(a, 6., WHITE, 0.98)
    } else if s.hover == Some(ac) {
        p.fill(a, 6., 0xe1edff, 0.8)
    }
    p.text(
        label,
        a,
        12.,
        if selected { BLUE } else { INK },
        selected,
        true,
    );
    h.push((ac, a));
}
fn arrows(
    p: &Painter,
    s: &State,
    hits: &mut Hits,
    area: Rect,
    span: std::ops::Range<usize>,
    dims: (usize, usize),
    groups: bool,
) {
    let (count, step) = dims;
    for (i, can) in [span.start > 0, span.end < count].into_iter().enumerate() {
        let a = r(area.x + i as f32 * (area.w - 28.), area.y, 28., area.h);
        if can {
            let target = if i == 0 { span.start - step } else { span.end };
            let action = Action::Board(if groups {
                Cmd::GroupOffset(target)
            } else {
                Cmd::Offset(target)
            });
            if s.hover == Some(action) {
                p.fill(a, 6., 0x80b1ef, 0.25)
            }
            hits.push((action, a));
        }
        let d = if i == 0 { -1. } else { 1. };
        p.polyline(
            &[
                (a.cx() - d * 2., a.cy() - 4.),
                (a.cx() + d * 2., a.cy()),
                (a.cx() - d * 2., a.cy() + 4.),
            ],
            if can { BLUE } else { 0x97a8ba },
            1.7,
        );
    }
    p.text(
        &format!("{} / {}", span.start / step + 1, count.div_ceil(step)),
        area,
        11.5,
        MID,
        false,
        true,
    );
}
fn human(e: &Entry) -> String {
    let Some(b) = e.size_bytes else {
        return "文件夹".into();
    };
    if b > 1024 * 1024 * 1024 {
        format!("{:.1} GB", b as f64 / 1073741824.)
    } else if b > 1024 * 1024 {
        format!("{:.1} MB", b as f64 / 1048576.)
    } else if b > 1024 {
        format!("{:.1} KB", b as f64 / 1024.)
    } else {
        format!("{b} B")
    }
}
pub fn draw(p: &Painter, s: &State, b: &Board, canvas: Rect, h: &mut Hits) {
    let w = canvas.w;
    let height = canvas.h;
    let side = r(w, 0., crate::layout::SIDE, height);
    p.fill(side, 0., 0xfafbfd, 1.);
    p.fill(r(w, 0., 1., height), 0., 0xe1e8f0, 1.);
    let x = w + 21.;
    let width = side.w - 42.;
    p.text("文件分组", r(x, 19., 114., 29.), 19., INK, true, false);
    let k = group_count(height);
    let visible = range(b.group_offset, b.groups.len(), k);
    if b.groups.len() > k {
        arrows(
            p,
            s,
            h,
            r(side.right() - 132., 20., 115., 28.),
            visible.clone(),
            (b.groups.len(), k),
            true,
        )
    } else {
        p.text(
            &format!(
                "{} 项",
                b.groups.iter().map(|g| g.items.len()).sum::<usize>()
            ),
            r(x + 146., 22., 86., 24.),
            12.,
            MID,
            false,
            true,
        );
    }
    for (i, j) in visible.enumerate() {
        let g = &b.groups[j];
        let a = r(x - 4., 65. + i as f32 * 40., width + 8., 36.);
        let ac = Action::Board(Cmd::Group(j));
        let on = j == b.group;
        if on || s.hover == Some(ac) {
            p.fill(a, 7., if on { 0xe1edfe } else { 0xebf0f7 }, 1.);
        }
        let col = if on { BLUE } else { INK };
        let custom = g.title != g.kind.label();
        crate::icons::file(p, r(a.x + 9., a.y + 7., 22., 22.), g.kind, "", custom);
        p.text(&g.title, r(a.x + 42., a.y, 142., a.h), 13., col, on, false);
        p.text(
            &g.items.len().to_string(),
            r(a.right() - 47., a.y, 43., a.h),
            12.,
            if on { BLUE } else { MID },
            on,
            true,
        );
        h.push((ac, a));
    }
    p.text(
        "仅预览分组，不移动原文件",
        r(x, height - 86., width, 20.),
        11.5,
        MID,
        false,
        true,
    );
    let back = r(x, height - 58., width, 36.);
    let ac = Action::Board(Cmd::Back);
    p.fill(
        back,
        8.,
        if s.hover == Some(ac) {
            0x1d5bb8
        } else {
            0x276bd4
        },
        1.,
    );
    p.text("返回主页", back, 13., WHITE, true, true);
    h.push((ac, back));

    let tab_count = if b.cat.sources.len() == 1 {
        1
    } else {
        b.cat.sources.len() + 1
    };
    let tab_w = source_width(w, tab_count);
    let tabs = r(20., 19., tab_count as f32 * tab_w + 6., 35.);
    p.glass(tabs, 10., 0xeef6ff, 0.84);
    for i in 0..tab_count {
        let source = if tab_count == 1 || i == 0 {
            None
        } else {
            Some(b.cat.sources[i - 1])
        };
        let label = if tab_count == 1 {
            b.cat.sources[0].label()
        } else {
            source.map_or("全部", |f| f.label())
        };
        button(
            p,
            s,
            h,
            r(tabs.x + 3. + i as f32 * tab_w, tabs.y + 3., tab_w - 1., 29.),
            label,
            Cmd::Filter(source),
            b.filter == source,
        );
    }
    let live = matches!(b.origin, Origin::Home | Origin::Pictures);
    if live {
        let a = r(w - 140., 19., 120., 35.);
        p.glass(a, 9., 0xf9fcff, 0.82);
        button(
            p,
            s,
            h,
            r(a.x + 2., a.y + 3., 75., 29.),
            if b.origin == Origin::Home {
                "图片库"
            } else {
                "桌面与下载"
            },
            Cmd::Switch,
            false,
        );
        p.fill(r(a.x + 78., a.y + 9., 1., 17.), 0., 0xa9b8c6, 1.);
        button(
            p,
            s,
            h,
            r(a.x + 80., a.y + 3., 38., 29.),
            "刷新",
            Cmd::Refresh,
            false,
        );
    } else {
        let tag = r(w - 118., 19., 98., 35.);
        p.glass(tag, 9., 0xf5faff, 0.8);
        p.text(
            if b.cat.demo {
                "示例方案"
            } else {
                "方案快照"
            },
            tag,
            12.,
            INK,
            false,
            true,
        );
    }
    let card = r(20., 69., w - 40., height - 146.);
    let tint = crate::layout::TINTS[s.style.tint].0;
    let dark = s.style.tint == 5;
    let fg = if dark { 0xf8fdff } else { INK };
    let low = if dark { 0xe1f0ff } else { 0x39516b };
    let alpha = s.style.get(Metric::Opacity) as f32 / 100.;
    p.glass(card, s.style.get(Metric::Corner) as f32, tint, alpha);
    let (cols, rows) = capacity(canvas);
    if let Some(g) = b.group() {
        let count = g.items.len();
        let span = range(b.offset, count, cols * rows);
        let tit = r(card.x + 17., card.y + 9., card.w - 155., 29.);
        p.text(
            &g.title,
            tit,
            s.style.get(Metric::Title) as f32 + 1.,
            fg,
            true,
            false,
        );
        let bar = r(card.right() - 133., card.y + 9., 120., 28.);
        if count > cols * rows {
            p.fill(bar, 8., 0xf8fbff, 0.88);
            arrows(p, s, h, bar, span.clone(), (count, cols * rows), false)
        } else {
            p.text(
                &format!("{count} 项"),
                r(bar.right() - 63., bar.y, 63., bar.h),
                12.,
                low,
                false,
                true,
            )
        }
        p.fill(
            r(card.x + 15., card.y + 45., card.w - 30., 1.),
            0.,
            fg,
            0.12,
        );
        let row_height = ((card.h - 56.) / rows as f32).min(126.);
        let col_width = (card.w - 24.) / cols as f32;
        for (pos, n) in span.enumerate() {
            let item = g.items[n];
            let e = &b.cat.items[item];
            let action = Action::Board(Cmd::Inspect(item));
            let row = r(
                card.x + 12. + (pos % cols) as f32 * col_width,
                card.y + 51. + (pos / cols) as f32 * row_height,
                col_width,
                row_height,
            );
            let is_current = Some(item) == b.chosen;
            if is_current || s.hover == Some(action) {
                let color = if dark { 0xe6f0ff } else { 0x3273c9 };
                p.fill(
                    row.pad(2.),
                    6.,
                    color,
                    if is_current { 0.17 } else { 0.085 },
                );
                if is_current {
                    p.stroke(row.pad(2.), 6., color, 0.7, 1.)
                }
            }
            let cy = row.cy();
            let d = s.style.get(Metric::Icon) as f32;
            crate::icons::file(
                p,
                r(row.cx() - d / 2., cy - 7. - d, d, d),
                e.kind,
                &e.name,
                false,
            );
            p.wrapped(
                &e.name,
                r(row.x + 4., cy - 4., row.w - 8., 32.),
                11.5,
                fg,
                true,
            );
            let warn = b.shared.contains(&e.name.to_lowercase());
            let origin = if warn {
                format!("{} · 同名", e.source.label())
            } else {
                e.source.label().to_string()
            };
            let accent = match e.source {
                Source::Desktop => {
                    if dark {
                        0xb7ddff
                    } else {
                        0x12487d
                    }
                }
                Source::Downloads => {
                    if dark {
                        0xfed6e4
                    } else {
                        0x702845
                    }
                }
                _ => low,
            };
            p.text(
                &origin,
                r(row.x + 2., cy + 28., row.w - 4., 16.),
                10.5,
                if warn && !dark { 0x774000 } else { accent },
                false,
                true,
            );
            h.push((action, row));
        }
    } else {
        p.text(
            b.error.as_deref().unwrap_or("这个来源暂时没有可展示的项目"),
            card.pad(16.),
            13.,
            fg,
            false,
            true,
        );
    }
    let bar = r(20., height - 66., w - 40., 51.);
    p.fill(bar, 9., 0x11253d, 0.74);
    let inspecting = match s.hover {
        Some(Action::Board(Cmd::Inspect(i))) if i < b.cat.items.len() => Some(i),
        _ => b.chosen,
    };
    if let Some(i) = inspecting {
        let entry = &b.cat.items[i];
        let info = format!("{}  ·  {}", entry.source.label(), human(entry));
        p.text(
            &info,
            r(bar.x + 3., bar.y, 119., bar.h),
            11.,
            0xcbe4ff,
            false,
            true,
        );
        p.wrapped(
            &entry.name,
            r(bar.x + 128., bar.y + 4., bar.w - 140., 43.),
            12.,
            WHITE,
            false,
        );
    } else {
        let skipped = &b.cat.skipped;
        let unavailable = skipped.unreadable.saturating_add(skipped.links_or_offline);
        let hint = if unavailable > 0 {
            format!("跳过 {unavailable} 项不可读、离线或链接内容")
        } else if skipped.empty_media_folders > 0 {
            format!(
                "已略过 {} 个没有可见内容的文件夹",
                skipped.empty_media_folders
            )
        } else if b.cat.demo {
            "使用虚构文件名，点选可查看来源与大小".to_owned()
        } else if live {
            "只读查看顶层项目，点选可查看名称与大小".to_owned()
        } else {
            "显示保存时的分组，未重新扫描本机".to_owned()
        };
        p.text(&hint, bar.pad(5.), 12., WHITE, false, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{HEIGHT, MIN_H, MIN_W, WIDTH, stage};
    fn many(count: usize) -> Board {
        let mut c = Catalog::new(DEFAULT_SOURCES.to_vec(), true);
        for i in 0..count {
            let item = Entry::new(
                DEFAULT_SOURCES[i % 2],
                format!("文件{i}.pdf"),
                false,
                Some(120),
                None,
            );
            c.items.push(item);
        }
        Board::new(c, Origin::Demo)
    }
    #[test]
    fn resize_and_page_no_omissions() {
        for (w, h) in [
            (MIN_W, MIN_H),
            (WIDTH, HEIGHT),
            (1920., 1080.),
            (810., 524.),
        ] {
            let a = stage(w, h);
            assert!(20. + 6. + 3. * source_width(a.w, 3) + 8. <= a.w - 140.);
            let (cols, rows) = capacity(a);
            let cap = cols * rows;
            let mut s = State {
                browsing: true,
                board: Some(many(171)),
                ..Default::default()
            };
            let mut seen = vec![];
            loop {
                let b = s.board.as_ref().unwrap();
                let g = b.group().unwrap();
                seen.extend_from_slice(&g.items[range(b.offset, g.items.len(), cap)]);
                if !scroll(&mut s, a, false, true) {
                    break;
                }
            }
            assert_eq!(seen, (0..171).collect::<Vec<_>>());
            while scroll(&mut s, a, false, false) {}
            assert_eq!(s.board.as_ref().unwrap().offset, 0);
            assert_eq!(range(170, 171, cap).end, 171);
        }
    }
    #[test]
    fn select_and_switch() {
        let mut b = many(19);
        b.update(Cmd::Inspect(1));
        assert!(b.has_selection());
        b.update(Cmd::Filter(Some(Source::Desktop)));
        assert_eq!(b.group().unwrap().items.len(), 10);
        assert!(!b.has_selection());
        b.update(Cmd::Filter(Some(Source::Downloads)));
        assert_eq!(b.group().unwrap().items.len(), 9);
        b.update(Cmd::Filter(None));
        assert_eq!(b.group().unwrap().items.len(), 19);
        b.update(Cmd::Offset(100));
        assert_eq!(b.offset, 0);
    }
    #[test]
    fn snapshot_cannot_refresh_or_switch_into_real_data() {
        let mut b = Board::new(Catalog::demo(), Origin::Plan);
        b.update(Cmd::Refresh);
        b.update(Cmd::Switch);
        assert!(b.cat.demo);
        assert_eq!(b.origin, Origin::Plan);
        assert_eq!(b.shared.len(), 1);
    }
    #[test]
    fn group_pages_and_empty_view() {
        let c = Catalog::demo();
        let mut s = State {
            browsing: true,
            board: Some(Board::new(c, Origin::Demo)),
            ..Default::default()
        };
        let a = stage(MIN_W, MIN_H);
        assert!(scroll(&mut s, a, true, true));
        assert!(!scroll(&mut s, a, true, true));
        assert!(scroll(&mut s, a, true, false));
        s.board = Some(many(0));
        assert!(!scroll(&mut s, a, false, true));
    }
}
