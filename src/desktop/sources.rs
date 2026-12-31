//! Opt-in sources share the app picker draft and commit only on Apply.
use super::*;
use crate::desktop::{
    discover,
    portable::{self, Found, Report},
};
const TOP: f32 = 176.;
const ROW: f32 = 78.;
fn rows(h: f32) -> usize {
    ((h - TOP - 72.) / ROW).floor().max(1.) as usize
}
fn count(r: &Report) -> usize {
    r.items.len() + r.ambiguous.len()
}
fn compact(s: &str, w: f32) -> String {
    let limit = (w / 7.).max(12.) as usize;
    let len = s.chars().count();
    if len <= limit {
        return s.into();
    }
    format!(
        "{}…{}",
        s.chars().take(6).collect::<String>(),
        s.chars().skip(len + 7 - limit).collect::<String>()
    )
}
impl Manager {
    pub fn portable(&mut self) {
        self.panel = Default::default();
        self.extra = Some(Cmd::Portable);
    }
    pub fn demo_portable(&mut self) {
        self.portable();
        let mut report = Report {
            root: r"D:\Games".into(),
            ..Default::default()
        };
        let lib = Rc::get_mut(&mut self.lib).unwrap();
        for (title, path, why, existing) in [
            (
                "星海远航",
                r"D:\Games\Voyage\Voyage\Binaries\Win64\Voyage-Win64-Shipping.exe",
                "游戏启动说明.txt",
                false,
            ),
            (
                "方格工坊",
                r"D:\Games\Workshop\Workshop.exe",
                "同名主程序",
                true,
            ),
            ("原野漫游", r"D:\Games\Meadow\Launcher.exe", "启动器", false),
        ] {
            lib.apps.push(App {
                id: title.into(),
                title: title.into(),
                category: "游戏".into(),
                sub: String::new(),
                path: path.into(),
                pending: !existing,
            });
            report.items.push(Found {
                id: title.into(),
                title: title.into(),
                path: path.into(),
                why: why.into(),
                existing,
            });
        }
        lib.portable.push(report);
    }
    fn report(&self) -> Option<&Report> {
        self.lib.portable.get(self.root_index)
    }
    pub(super) fn source_scroll(&mut self, forward: bool, amount: usize, h: f32) {
        let max = self.report().map_or(0, count).saturating_sub(rows(h));
        let start = self.candidate_offset.min(max);
        self.candidate_offset = if forward {
            (start + amount).min(max)
        } else {
            start.saturating_sub(amount)
        };
    }
    pub(super) fn sources(&mut self, cmd: Cmd, h: f32) -> DResult<()> {
        let mut draft = self.p.clone();
        let mut focus = None;
        match cmd {
            Cmd::AddRoot => {
                let Some(path) = discover::dialog("folder")? else {
                    return Ok(());
                };
                portable::add(&mut draft.portable_roots, &path)?;
                focus = draft
                    .portable_roots
                    .difference(&self.p.portable_roots)
                    .next()
                    .cloned();
            }
            Cmd::RemoveRoot => {
                if let Some(r) = self.report() {
                    draft.portable_roots.remove(&r.root);
                }
            }
            Cmd::RootStep(next) => {
                self.root_index = if next {
                    (self.root_index + 1).min(self.lib.portable.len().saturating_sub(1))
                } else {
                    self.root_index.saturating_sub(1)
                };
                self.candidate_offset = 0;
                return Ok(());
            }
            Cmd::ResultStep(next) => {
                self.source_scroll(next, rows(h), h);
                return Ok(());
            }
            Cmd::Review(i) => {
                self.query = self.lib.apps.get(i).ok_or("请重新扫描")?.title.clone();
                self.extra = None;
                self.scope = 0;
                self.reset_filter();
                self.section_action(Cmd::Expand(true), h);
                return Ok(());
            }
            Cmd::RescanRoots => {}
            _ => return Ok(()),
        }
        let lib = Library::load_with(&draft)?;
        self.p = draft;
        self.root_index = lib
            .portable
            .iter()
            .position(|r| Some(&r.root) == focus.as_ref())
            .unwrap_or_else(|| self.root_index.min(lib.portable.len().saturating_sub(1)));
        self.candidate_offset = 0;
        self.lib = Rc::new(lib);
        self.reset_filter();
        self.scan_time = std::time::Instant::now();
        Ok(())
    }
}
pub(super) fn draw(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32) {
    let p = ui.p;
    p.text("便携扫描", r(22., 12., 170., 34.), 21., INK, true, false);
    ui.button(r(w - 226., 15., 86., 32.), Cmd::RescanRoots, "重新扫描", 0);
    ui.button(r(w - 132., 15., 112., 32.), Cmd::AddRoot, "＋ 添加目录", 2);
    p.text(
        "只扫描所选目录。新发现的程序等你勾选，移除目录会保留原文件和快捷方式。",
        r(23., 49., w - 42., 23.),
        12.,
        MUTED,
        false,
        false,
    );
    p.fill(r(20., 80., w - 40., 62.), 9., WHITE, 1.);
    let total = m.lib.portable.len();
    if m.root_index > 0 {
        ui.button(r(31., 95., 30., 30.), Cmd::RootStep(false), "‹", 0);
    }
    p.text(
        &format!("{} / {}", (m.root_index + 1).min(total), total),
        r(61., 94., 58., 32.),
        12.,
        INK,
        true,
        true,
    );
    if m.root_index + 1 < total {
        ui.button(r(119., 95., 30., 30.), Cmd::RootStep(true), "›", 0);
    }
    ui.button(
        r(w - 166., h - 54., 146., 36.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已应用"
        } else {
            "应用到桌面"
        },
        2,
    );
    ui.button(
        r(20., h - 54., 100., 36.),
        Cmd::Tool(Tool::Add),
        "手动选程序",
        0,
    );
    p.text(
        &format!("当前场景 · {}", m.p.view().name),
        r(132., h - 54., w - 308., 36.),
        12.,
        MUTED,
        false,
        false,
    );
    let Some(report) = m.report() else {
        p.text(
            "还没有扫描目录",
            r(161., 90., w - 200., 42.),
            14.,
            INK,
            true,
            false,
        );
        p.text(
            "添加游戏库或免安装软件所在的文件夹",
            r(20., h * 0.48, w - 40., 34.),
            16.,
            INK,
            true,
            true,
        );
        p.text(
            "优先匹配启动说明，跳过更新器和辅助程序",
            r(20., h * 0.48 + 37., w - 40., 24.),
            12.,
            MUTED,
            false,
            true,
        );
        return;
    };
    p.text(
        &compact(&report.root, w - 301.),
        r(165., 91., w - 301., 40.),
        13.,
        INK,
        true,
        false,
    );
    ui.button(r(w - 123., 95., 91., 30.), Cmd::RemoveRoot, "移除目录", 0);
    let n = count(report);
    let first = m.candidate_offset.min(n.saturating_sub(rows(h)));
    let end = (first + rows(h)).min(n);
    let status = if report.unavailable {
        "目录不可用，请检查磁盘或路径".to_string()
    } else {
        format!(
            "找到 {} 项   ·   待手选 {} 项{}",
            report.items.len(),
            report.ambiguous.len(),
            if report.truncated || report.skipped > 0 {
                "   ·   部分内容未扫描"
            } else {
                ""
            }
        )
    };
    p.text(
        &status,
        r(22., 143., w - 211., 31.),
        12.,
        MUTED,
        false,
        false,
    );
    if n > rows(h) {
        if first > 0 {
            ui.button(r(w - 173., 145., 32., 27.), Cmd::ResultStep(false), "‹", 0);
        }
        p.text(
            &format!("{}–{} / {}", first + 1, end, n),
            r(w - 141., 144., 90., 29.),
            12.,
            INK,
            false,
            true,
        );
        if end < n {
            ui.button(r(w - 51., 145., 31., 27.), Cmd::ResultStep(true), "›", 0);
        }
    }
    if n == 0 && !report.unavailable {
        p.text(
            "未匹配到启动程序，可以手动选择 EXE。",
            r(22., TOP + 20., w - 44., 28.),
            14.,
            MUTED,
            false,
            true,
        );
    }
    for j in first..end {
        let y = TOP + (j - first) as f32 * ROW;
        p.fill(r(20., y, w - 40., ROW - 5.), 8., WHITE, 1.);
        let Some(item) = report.items.get(j) else {
            p.text(
                "启动入口不明确，请手动选程序",
                r(35., y + 5., w - 182., 30.),
                13.,
                0x925515,
                true,
                false,
            );
            p.text(
                &compact(&report.ambiguous[j - report.items.len()], w - 70.),
                r(35., y + 38., w - 70., 24.),
                12.,
                MUTED,
                false,
                false,
            );
            ui.button(
                r(w - 133., y + 7., 100., 29.),
                Cmd::Tool(Tool::Add),
                "手动选择",
                1,
            );
            continue;
        };
        let Some(i) = m.lib.apps.iter().position(|a| a.id == item.id) else {
            continue;
        };
        let a = &m.lib.apps[i];
        let label = if item.existing {
            "已有入口"
        } else if m.p.reviewed.contains(&a.id) {
            "已确认"
        } else {
            "待归入"
        };
        let active = m.checked(i);
        p.disk(37., y + 18., 3.5, if active { 0x1e926b } else { BLUE }, 1.);
        p.text(
            &item.title,
            r(49., y + 3., w - 311., 28.),
            14.,
            INK,
            true,
            false,
        );
        ui.button(
            r(w - 250., y + 7., 114., 29.),
            Cmd::Tool(Tool::Main(i)),
            &format!("{}  ›", m.lib.category(&m.p, a)),
            0,
        );
        ui.button(
            r(w - 128., y + 7., 96., 29.),
            Cmd::Toggle(i),
            if active {
                "取消展示"
            } else {
                "加入场景"
            },
            if active { 0 } else { 1 },
        );
        p.text(
            &format!("{label}  ·  {}", item.why),
            r(49., y + 29., w - 215., 20.),
            11.,
            MUTED,
            false,
            false,
        );
        p.text(
            &compact(&item.path, w - 168.),
            r(49., y + 47., w - 168., 22.),
            11.5,
            MUTED,
            false,
            false,
        );
        ui.button(
            r(w - 112., y + 41., 80., 25.),
            Cmd::Review(i),
            "查看分组",
            0,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn portable_page_review_preserves_other_choices() {
        use windows::Win32::System::Com::*;
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok().unwrap();
        }
        let mut m = Manager::panel_example().unwrap();
        m.demo_portable();
        m.sources(Cmd::ResultStep(true), 470.).unwrap();
        assert_eq!(m.candidate_offset, 1);
        let style = crate::layout::Style::default();
        let original = m.p.clone();
        m.work(Cmd::Toggle(0), 470., &style).unwrap();
        assert!(m.checked(0) && !m.checked(1));
        assert_eq!(m.p.views[1], original.views[1]);
        m.sources(Cmd::Review(0), 470.).unwrap();
        assert_eq!(m.tree().matches, vec![0]);
        assert!(m.extra.is_none());
        drop(m);
        unsafe {
            CoUninitialize();
        }
    }
}
