use super::*;
use griddesk_preview::{KINDS, Source};
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileCmd {
    Source(bool),
    Rule(usize),
    All(bool),
    Search,
    Clear,
    Toggle(usize),
    Reset(usize),
    Page(bool),
    Hidden,
    Reload,
    Batch(bool),
}
#[derive(Default, Clone)]
pub(super) struct List {
    pub items: Vec<Item>,
    download: bool,
    offset: usize,
    query: String,
    pub edit: bool,
    hidden: bool,
}
fn capacity(h: f32) -> usize {
    ((h - 268.) / 38.).floor().max(1.) as usize
}
impl List {
    pub fn key(&mut self, c: char) {
        if c == '\u{8}' {
            self.query.pop();
        } else if !c.is_control() && self.query.chars().count() < 60 {
            self.query.push(c);
        }
        self.offset = 0;
    }
    fn source(&self) -> Source {
        if self.download {
            Source::Downloads
        } else {
            Source::Desktop
        }
    }
}
impl Manager {
    pub(super) fn load_files(&mut self) -> DResult<()> {
        self.files.offset = 0;
        self.files.items.clear();
        self.files.items = file_list(self.p.downloads.unwrap_or(self.lib.downloads))?;
        Ok(())
    }
    fn file_on(&self, i: usize) -> bool {
        let e = &self.files.items[i];
        let v = self.p.view();
        !v.hidden.contains(&file_group(v, e)) && file_visible(v, v.origin(&self.lib), e)
    }
    fn file_matches(&self) -> Vec<usize> {
        let src = self.files.source();
        let q = self.files.query.trim().to_lowercase();
        self.files
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                (e.source == Some(src)
                    && (!self.files.hidden || !self.file_on(i))
                    && (q.is_empty()
                        || e.title.to_lowercase().contains(&q)
                        || file_group(self.p.view(), e).to_lowercase().contains(&q)))
                .then_some(i)
            })
            .collect()
    }
    fn rules(&self) -> std::collections::BTreeSet<String> {
        let v = self.p.view();
        v.file_rules
            .get(self.files.source().key())
            .cloned()
            .unwrap_or_else(|| {
                if v.automatic_files.unwrap_or(v.origin(&self.lib).files) {
                    KINDS.iter().map(|k| k.key().to_owned()).collect()
                } else {
                    Default::default()
                }
            })
    }
    fn select_file(&mut self, i: usize, on: Option<bool>) {
        let e = &self.files.items[i];
        let group = file_group(self.p.view(), e);
        let v = self.p.view_mut();
        if on == Some(true) && v.hidden.remove(&group) {
            for other in &self.files.items {
                if file_group(v, other) == group {
                    v.hidden_files.insert(other.id.clone());
                }
            }
        }
        v.hidden_files.remove(&e.id);
        v.hidden_files
            .remove(e.id.split('#').next().unwrap_or_default());
        if let Some(b) = on {
            v.file_choices.insert(e.id.clone(), b);
        } else {
            v.file_choices.remove(&e.id);
        }
    }
    pub(super) fn file_scroll(&mut self, forward: bool, n: usize, h: f32) {
        let max = self.file_matches().len().saturating_sub(capacity(h));
        self.files.offset = if forward {
            (self.files.offset + n).min(max)
        } else {
            self.files.offset.min(max).saturating_sub(n)
        };
    }
    pub(super) fn file_action(&mut self, op: FileCmd, h: f32) -> DResult<()> {
        let src = self.files.source().key().to_owned();
        match op {
            FileCmd::Source(download) => {
                self.files.download = download;
                self.files.offset = 0;
            }
            FileCmd::Rule(k) => {
                let key = KINDS[k].key().to_owned();
                let mut rules = self.rules();
                if !rules.remove(&key) {
                    rules.insert(key);
                }
                self.p.view_mut().file_rules.insert(src, rules);
            }
            FileCmd::All(all) => {
                let set = if all {
                    KINDS.iter().map(|k| k.key().to_owned()).collect()
                } else {
                    Default::default()
                };
                self.p.view_mut().file_rules.insert(src, set);
            }
            FileCmd::Search => self.files.edit = true,
            FileCmd::Clear => {
                self.files.edit = true;
                self.files.query.clear();
                self.files.offset = 0;
            }
            FileCmd::Toggle(i) => self.select_file(i, Some(!self.file_on(i))),
            FileCmd::Reset(i) => self.select_file(i, None),
            FileCmd::Batch(v) => {
                for i in self.file_matches() {
                    self.select_file(i, Some(v));
                }
            }
            FileCmd::Page(next) => self.file_scroll(next, capacity(h), h),
            FileCmd::Hidden => {
                self.files.hidden = !self.files.hidden;
                self.files.offset = 0;
            }
            FileCmd::Reload => self.load_files()?,
        }
        Ok(())
    }
}
pub(super) fn draw(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32) {
    let p = ui.p;
    let list = &m.files;
    let src = list.source();
    let downloads = m.p.downloads.unwrap_or(m.lib.downloads);
    let v = m.p.view();
    p.text("文件整理", r(22., 12., 138., 36.), 21., INK, true, false);
    p.text(
        &format!("当前场景 · {}", v.name),
        r(138., 14., w - 426., 32.),
        12.,
        MUTED,
        false,
        false,
    );
    ui.button(
        r(w - 270., 14., 158., 32.),
        Cmd::Downloads,
        if downloads {
            "下载目录 · 已启用"
        } else {
            "下载目录 · 已关闭"
        },
        u8::from(downloads),
    );
    ui.button(
        r(w - 104., 14., 82., 32.),
        Cmd::File(FileCmd::Reload),
        "刷新",
        0,
    );
    for (i, name) in ["桌面", "下载"].iter().enumerate() {
        ui.button(
            r(22. + i as f32 * 83., 60., 79., 32.),
            Cmd::File(FileCmd::Source(i == 1)),
            name,
            if (i == 1) == list.download { 2 } else { 0 },
        );
    }
    let disabled = src == Source::Downloads && !downloads;
    if disabled {
        p.text(
            "启用下载目录后，可以为此场景单独设置规则。",
            r(28., 122., w - 50., 36.),
            14.,
            MUTED,
            false,
            false,
        );
    } else {
        p.text(
            "自动显示的类型",
            r(203., 60., 135., 32.),
            12.,
            INK,
            true,
            false,
        );
        ui.button(
            r(w - 228., 60., 92., 32.),
            Cmd::File(FileCmd::All(true)),
            "全部类型",
            0,
        );
        ui.button(
            r(w - 132., 60., 110., 32.),
            Cmd::File(FileCmd::All(false)),
            "仅指定项目",
            0,
        );
        let rules = m.rules();
        let unit = (w - 40.) / 9.;
        for (k, kind) in KINDS.iter().enumerate() {
            ui.button(
                r(22. + k as f32 * unit, 101., unit - 4., 30.),
                Cmd::File(FileCmd::Rule(k)),
                kind.label(),
                u8::from(rules.contains(kind.key())),
            );
        }
        let query = r(22., 146., w - 343., 32.);
        p.fill(query, 6., WHITE, 1.);
        p.stroke(query, 6., if list.edit { BLUE } else { 0xd6e0eb }, 1., 1.);
        p.text(
            if list.query.is_empty() {
                "搜索文件、文件夹或分组"
            } else {
                &list.query
            },
            r(34., 146., query.w - 48., 32.),
            12.,
            MUTED,
            false,
            false,
        );
        ui.h.push((Action::Apps(Cmd::File(FileCmd::Search)), query));
        if !list.query.is_empty() {
            ui.button(
                r(query.right() - 29., 148., 27., 28.),
                Cmd::File(FileCmd::Clear),
                "×",
                0,
            );
        }
        ui.button(
            r(w - 311., 146., 101., 32.),
            Cmd::File(FileCmd::Hidden),
            if list.hidden {
                "显示全部"
            } else {
                "只看未展示"
            },
            u8::from(list.hidden),
        );
        ui.button(
            r(w - 205., 146., 89., 32.),
            Cmd::File(FileCmd::Batch(true)),
            "勾选匹配",
            0,
        );
        ui.button(
            r(w - 111., 146., 89., 32.),
            Cmd::File(FileCmd::Batch(false)),
            "取消匹配",
            0,
        );
        let ids = m.file_matches();
        let cap = capacity(h);
        let start = list.offset.min(ids.len().saturating_sub(cap));
        let area = r(22., 189., w - 44., cap as f32 * 38. + 4.);
        p.fill(area, 9., WHITE, 1.);
        if ids.is_empty() {
            p.text("没有符合条件的项目", area, 13., MUTED, false, true);
        }
        for (j, &i) in ids.iter().skip(start).take(cap).enumerate() {
            let e = &list.items[i];
            let y = 191. + j as f32 * 38.;
            let on = m.file_on(i);
            let cmd = Action::Apps(Cmd::File(FileCmd::Toggle(i)));
            let hit = r(26., y, w - 295., 37.);
            if ui.s.hover == Some(cmd) {
                p.fill(hit, 5., 0xedf5ff, 1.);
            }
            ui.h.push((cmd, hit));
            super::picker::check(p, 36., y + 18., usize::from(on), 1);
            p.text(&e.title, r(68., y, w - 347., 36.), 12.5, INK, false, false);
            ui.button(
                r(w - 264., y + 4., 123., 29.),
                Cmd::Tool(Tool::File(i)),
                &format!("{}  ⌄", file_group(v, e)),
                0,
            );
            let custom = v.file_choices.contains_key(&e.id) || v.hidden_files.contains(&e.id);
            if custom {
                ui.button(
                    r(w - 132., y + 4., 100., 29.),
                    Cmd::File(FileCmd::Reset(i)),
                    "恢复规则",
                    1,
                );
            } else {
                p.text(
                    "跟随规则",
                    r(w - 132., y + 4., 100., 29.),
                    11.,
                    MUTED,
                    false,
                    true,
                );
            }
        }
        p.text(
            &format!(
                "{}–{} / {} 项  ·  单独勾选优先于类型规则",
                if ids.is_empty() { 0 } else { start + 1 },
                (start + cap).min(ids.len()),
                ids.len()
            ),
            r(23., h - 59., w - 336., 35.),
            11.5,
            MUTED,
            false,
            false,
        );
        for (j, next) in [false, true].into_iter().enumerate() {
            if (!next && start > 0) || (next && start + cap < ids.len()) {
                ui.button(
                    r(w - 296. + j as f32 * 45., h - 59., 41., 35.),
                    Cmd::File(FileCmd::Page(next)),
                    if next { "›" } else { "‹" },
                    0,
                );
            }
        }
    }
    ui.button(
        r(w - 186., h - 59., 164., 35.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已应用"
        } else {
            "应用到桌面"
        },
        2,
    );
}
