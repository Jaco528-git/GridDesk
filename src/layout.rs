//! DIP geometry. No Windows handles, file system or persisted 1.x state.
pub const W: f32 = 336.;
pub const H: f32 = 168.;
pub const SIDE: f32 = 274.;
pub const WIDTH: f32 = 940.;
pub const HEIGHT: f32 = 564.;
pub const MIN_W: f32 = 672.;
pub const MIN_H: f32 = 470.;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}
pub fn r(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect { x, y, w, h }
}
impl Rect {
    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }
    pub fn cx(self) -> f32 {
        self.x + self.w * 0.5
    }
    pub fn cy(self) -> f32 {
        self.y + self.h * 0.5
    }
    pub fn has(self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.right() && p.1 >= self.y && p.1 < self.bottom()
    }
    pub fn pad(self, d: f32) -> Self {
        r(self.x + d, self.y + d, self.w - 2. * d, self.h - 2. * d)
    }
    pub fn shift(self, x: f32, y: f32) -> Self {
        r(self.x + x, self.y + y, self.w, self.h)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Media,
    Docs,
    Folders,
    Packages,
}
pub const PAGES: [Page; 4] = [Page::Media, Page::Docs, Page::Folders, Page::Packages];
impl Page {
    pub fn name(self) -> &'static str {
        match self {
            Self::Media => "影音娱乐",
            Self::Folders => "文件夹",
            Self::Docs => "文档",
            Self::Packages => "安装包",
        }
    }
    pub fn group(self, n: usize) -> &'static str {
        match (self, n) {
            (Self::Media, 0) => "视频",
            (Self::Media, _) => "音乐",
            (_, 0) => "桌面",
            _ => "下载",
        }
    }
    pub fn names(self) -> [&'static str; 8] {
        match self {
            Self::Media => [
                "哔哩哔哩",
                "YouTube",
                "抖音",
                "PotPlayer",
                "网易云音乐",
                "QQ 音乐",
                "Spotify",
                "全民K歌",
            ],
            Self::Folders => [
                "课程资料",
                "阅读笔记",
                "工作文档",
                "设计素材",
                "旅行计划",
                "会议记录",
                "项目归档",
                "照片备份",
            ],
            Self::Docs => [
                "汇报.docx",
                "统计.xlsx",
                "手册.pdf",
                "分享.pptx",
                "通知.docx",
                "清单.xlsx",
                "手册.pdf",
                "课件.pptx",
            ],
            Self::Packages => [
                "工具.exe",
                "播放器.msi",
                "音频.exe",
                "助手.msix",
                "笔记.exe",
                "网盘.msi",
                "剪辑.exe",
                "字体.msix",
            ],
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metric {
    Opacity,
    Corner,
    Icon,
    Title,
    Subtitle,
}
pub const METRICS: [Metric; 5] = [
    Metric::Opacity,
    Metric::Corner,
    Metric::Icon,
    Metric::Title,
    Metric::Subtitle,
];
impl Metric {
    pub fn range(self) -> (u8, u8) {
        match self {
            Self::Opacity => (25, 95),
            Self::Corner => (0, 20),
            Self::Icon => (26, 38),
            Self::Title => (11, 18),
            Self::Subtitle => (11, 18),
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Opacity => "底色不透明度",
            Self::Corner => "外框圆角",
            Self::Icon => "图标大小",
            Self::Title => "大分类标题字号",
            Self::Subtitle => "小分类标题字号",
        }
    }
    pub fn format(self, val: u8) -> String {
        format!("{val}{}", if self == Self::Opacity { "%" } else { " px" })
    }
}
pub const TINTS: [(u32, &str); 6] = [
    (0xeff6fd, "雾白"),
    (0xd9eaff, "晴蓝"),
    (0xe0f5eb, "薄荷"),
    (0xefe5ff, "淡紫"),
    (0xffeadb, "杏色"),
    (0x21334b, "墨蓝"),
];
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub grouped: bool,
    pub tint: usize,
    pub metrics: [u8; 5],
}
impl Default for Style {
    fn default() -> Self {
        Self {
            grouped: true,
            tint: 0,
            metrics: [64, 9, 34, 15, 14],
        }
    }
}
impl Style {
    // The rule, the centered caption and its padding stay inside the small panel.
    pub fn subtitle_height(&self) -> f32 {
        (self.get(Metric::Subtitle) as f32 * 1.43).ceil() + 4.
    }
    pub fn get(&self, m: Metric) -> u8 {
        self.metrics[m as usize]
    }
    pub fn set(&mut self, m: Metric, value: i32) {
        let (a, b) = m.range();
        self.metrics[m as usize] = value.clamp(a.into(), b.into()) as u8;
    }
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Action {
    Apps(crate::desktop::manager::Cmd),
    Board(crate::board::Cmd),
    Tab(usize),
    Source(usize),
    Mode(bool),
    Tint(usize),
    Slider(Metric),
    Mood(usize),
    Menu,
    Count(usize),
    Position,
    Reset,
    Save,
    Move,
    Select(usize),
}
#[derive(Clone, Copy, Debug)]
pub enum Drag {
    AppScroll(Rect, f32),
    Member(usize, Rect, (f32, f32), (f32, f32), bool),
    Slider(Metric, Rect),
    Pane(f32, f32),
}
#[derive(Clone, Debug)]
pub struct State {
    pub manager: Option<crate::desktop::manager::Manager>,
    pub managing: bool,
    pub height: f32,
    pub board: Option<crate::board::Board>,
    pub browsing: bool,
    pub style: Style,
    pub page: Page,
    pub source: usize,
    pub mood: usize,
    pub count: usize,
    pub menu: bool,
    pub selected: Option<usize>,
    pub hover: Option<Action>,
    pub focus: Option<Action>,
    pub drag: Option<Drag>,
    pub position: (f32, f32),
    pub saved: Option<bool>,
}
impl Default for State {
    fn default() -> Self {
        Self {
            manager: None,
            managing: false,
            height: HEIGHT,
            board: None,
            browsing: false,
            style: Style::default(),
            page: Page::Media,
            source: 0,
            mood: 0,
            count: 8,
            menu: false,
            selected: None,
            hover: None,
            focus: None,
            drag: None,
            position: (0.5, 0.5),
            saved: None,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Cell {
    pub id: usize,
    pub rect: Rect,
}
impl Cell {
    pub fn icon(self, style: &Style) -> Rect {
        let d = style.get(Metric::Icon) as f32;
        r(
            self.rect.cx() - d * 0.5,
            self.rect.cy() - (d + 16.) * 0.5,
            d,
            d,
        )
    }
    pub fn label(self, style: &Style) -> Rect {
        r(
            self.rect.x,
            self.icon(style).bottom() + 2.,
            self.rect.w,
            14.,
        )
    }
}
#[derive(Debug)]
pub struct Card {
    pub outer: Rect,
    pub title: Rect,
    pub sections: Vec<Rect>,
    pub cells: Vec<Cell>,
}
impl Card {
    pub fn new(s: &State, stage: Rect) -> Self {
        let x = stage.x + 16. + (stage.w - W - 32.).max(0.) * s.position.0;
        let y = stage.y + 62. + (stage.h - s.card_height() - 124.).max(0.) * s.position.1;
        let outer = r(x.round(), y.round(), W, s.card_height());
        let title = r(outer.x, outer.y, W, 25.);
        let mut sections = vec![];
        let mut cells = vec![];
        let count = s.shown();
        let first = count.div_ceil(2);
        let second = count - first;
        let split = s.style.grouped && count >= 6 && first >= 2 && second >= 2;
        if split {
            for (group, n) in [first, second].into_iter().enumerate() {
                let area = r(
                    outer.x + 6. + group as f32 * 166.,
                    outer.y + 25.,
                    158.,
                    120. + s.style.subtitle_height(),
                );
                sections.push(area);
                for i in 0..n {
                    // Keep a complete title row above both icons, even at the largest size.
                    let rect = r(
                        area.x + 17. + (i % 2) as f32 * 62.,
                        area.y + s.style.subtitle_height() + (i / 2) as f32 * 62.,
                        62.,
                        58.,
                    );
                    cells.push(Cell {
                        id: group * 4 + i,
                        rect,
                    });
                }
            }
        } else {
            for i in 0..count {
                let id = match s.source {
                    1 => i,
                    2 => 4 + i,
                    _ if i < first => i,
                    _ => 4 + i - first,
                };
                cells.push(Cell {
                    id,
                    rect: r(
                        outer.x + 8. + (i % 4) as f32 * 80.,
                        outer.y + 25. + (i / 4) as f32 * 68.,
                        80.,
                        68.,
                    ),
                });
            }
        }
        Self {
            outer,
            title,
            sections,
            cells,
        }
    }
    pub fn caption(area: Rect) -> Rect {
        r(area.x + 5., area.y + 2., area.w - 10., area.h - 122.)
    }
}
pub fn stage(w: f32, h: f32) -> Rect {
    r(0., 0., w - SIDE, h)
}
impl State {
    pub fn shown(&self) -> usize {
        let n = self.count.clamp(1, 8);
        match self.source {
            1 => n.div_ceil(2),
            2 => n / 2,
            _ => n,
        }
    }
    pub fn card_height(&self) -> f32 {
        if self.shown() <= 4 {
            98.
        } else if self.style.grouped && self.shown() >= 6 {
            H + self.style.subtitle_height() - 17.
        } else {
            H
        }
    }
    pub fn reposition(&mut self, x: f32, y: f32, stage: Rect, release: bool) {
        fn axis(target: f32, min: f32, space: f32, snap: bool) -> f32 {
            if space <= 0. {
                return 0.5;
            }
            let value = (target - min).clamp(0., space);
            if !snap {
                return value / space;
            }
            let center = space * 0.5;
            // Snap to preview cells centered on the canvas, with explicit edge anchors.
            if value <= 8. {
                0.
            } else if space - value <= 8. {
                1.
            } else {
                ((value - center) / 12.)
                    .round()
                    .mul_add(12., center)
                    .clamp(0., space)
                    / space
            }
        }
        self.position = (
            axis(x, stage.x + 16., stage.w - W - 32., release),
            axis(
                y,
                stage.y + 62.,
                stage.h - self.card_height() - 124.,
                release,
            ),
        );
    }
    pub fn set_slide(&mut self, m: Metric, track: Rect, x: f32) {
        let (a, b) = m.range();
        let t = ((x - track.x) / track.w).clamp(0., 1.);
        self.style
            .set(m, (a as f32 + t * (b - a) as f32).round() as i32);
        self.saved = None;
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn inside(a: Rect, b: Rect) -> bool {
        a.x <= b.x && a.y <= b.y && a.right() >= b.right() && a.bottom() >= b.bottom()
    }
    #[test]
    fn captions_and_cells() {
        let mut s = State::default();
        let space = stage(WIDTH, HEIGHT);
        let card = Card::new(&s, space);
        assert_eq!((card.outer.w, card.outer.h), (336., s.card_height()));
        assert_eq!(card.sections.len(), 2);
        for (k, area) in card.sections.iter().enumerate() {
            let label = Card::caption(*area);
            assert!(inside(*area, label));
            for cell in &card.cells[4 * k..4 * k + 4] {
                assert!(inside(*area, cell.rect));
                assert!(cell.rect.y >= label.bottom());
            }
        }
        let a = card.cells[0];
        let b = card.cells[1];
        let c = card.cells[2];
        assert_eq!(b.rect.cx() - a.rect.cx(), 62.);
        assert_eq!(c.rect.cy() - a.rect.cy(), 62.);
        assert_eq!(c.icon(&s.style).y - a.label(&s.style).bottom(), 12.);
        for d in 26..=38 {
            s.style.set(Metric::Icon, d);
            assert!(c.icon(&s.style).y - a.label(&s.style).bottom() >= 8.);
        }
    }
    #[test]
    fn title_scales_are_independent() {
        let mut s = State::default();
        for size in 11..=18 {
            s.style.set(Metric::Subtitle, size);
            let c = Card::new(&s, stage(MIN_W, MIN_H));
            for (k, area) in c.sections.iter().enumerate() {
                let title = Card::caption(*area);
                assert_eq!(title.cx(), area.cx());
                assert!(title.bottom() <= c.cells[4 * k].rect.y);
            }
            assert_eq!(s.style.get(Metric::Title), 15);
        }
    }
    #[test]
    fn counts_and_modes() {
        let mut s = State::default();
        for page in PAGES {
            for count in 1..=8 {
                for split in [true, false] {
                    s.count = count;
                    s.page = page;
                    s.style.grouped = split;
                    let c = Card::new(&s, stage(MIN_W, MIN_H));
                    assert_eq!(c.cells.len(), count);
                    assert_eq!(c.sections.len() == 2, split && count >= 6);
                    for item in c.cells {
                        assert!(item.id < 8 && inside(c.outer, item.rect));
                    }
                }
            }
        }
    }
    #[test]
    fn source_views_keep_both_copies() {
        let mut s = State {
            page: Page::Docs,
            ..State::default()
        };
        let get = |s: &State| Card::new(s, stage(WIDTH, HEIGHT));
        assert_eq!(s.page.names()[2], s.page.names()[6]);
        for count in [5, 6, 8] {
            s.count = count;
            s.source = 0;
            let all = get(&s).cells.iter().map(|t| t.id).collect::<Vec<_>>();
            s.source = 1;
            let desk = get(&s);
            s.source = 2;
            let downloads = get(&s);
            assert!(
                desk.cells.iter().all(|i| i.id < 4) && downloads.cells.iter().all(|i| i.id >= 4)
            );
            assert!(desk.sections.is_empty() && downloads.sections.is_empty());
            assert_eq!(
                all,
                desk.cells
                    .iter()
                    .chain(&downloads.cells)
                    .map(|t| t.id)
                    .collect::<Vec<_>>()
            );
        }
    }
    #[test]
    fn clamp_and_drag() {
        let mut s = State::default();
        for scale in [1., 1.25, 1.5, 1.75, 2., 2.5] {
            let view = stage(MIN_W * scale, MIN_H * scale);
            for t in [-500., 36., 144., 4000.] {
                s.reposition(t, t, view, true);
                assert!(inside(view, Card::new(&s, view).outer));
            }
        }
    }
}
