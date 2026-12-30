use super::*;
use crate::desktop::{layout, screens};
const MODES: [&str; 5] = ["自动", "左侧", "右侧", "底部", "双侧"];
const DOCKS: [&str; 4] = ["原位记忆", "左屏优先", "主屏右侧", "仅避让"];
const FORM: [&str; 4] = ["跟随外观", "框内分组", "图标平铺", "独立卡片"];
const WIDTH: [&str; 4] = ["自动宽度", "窄卡", "标准", "宽卡"];
fn label(d: &DisplayPrefs, k: &str, t: Tool) -> String {
    match t {
        Tool::Pattern => MODES.get(d.mode as usize).unwrap_or(&MODES[0]).to_string(),
        Tool::Dock => DOCKS.get(d.dock as usize).unwrap_or(&DOCKS[0]).to_string(),
        Tool::Mode => FORM
            .get(*d.groups.get(k).unwrap_or(&0) as usize)
            .unwrap_or(&FORM[0])
            .to_string(),
        Tool::Width => WIDTH
            .get(*d.widths.get(k).unwrap_or(&0) as usize)
            .unwrap_or(&WIDTH[0])
            .to_string(),
        Tool::Icon => d.icons.get(k).cloned().unwrap_or("默认图标".into()),
        _ => k.into(),
    }
}
#[derive(Clone)]
pub(super) struct Plan {
    pub(super) restore: bool,
    map: screens::Screens,
    items: Vec<(String, layout::Place)>,
}
impl Manager {
    pub(super) fn layout_picker(&self, pop: &mut editor::Popup) -> DResult<()> {
        let t = pop.tool;
        pop.create = false;
        pop.current = label(&self.p.view().display, &self.card, t);
        let (title, list): (&str, &[&str]) = match t {
            Tool::Pattern => ("默认排列", &MODES),
            Tool::Dock => ("挂件停靠", &DOCKS),
            Tool::Mode => ("卡片排版", &FORM),
            Tool::Width => ("卡片宽度", &WIDTH),
            Tool::Icon => (
                "分类图标",
                &[
                    "默认图标",
                    "常用入口",
                    "AI 助手",
                    "影音娱乐",
                    "游戏",
                    "游戏插件",
                    "游戏平台",
                    "浏览器",
                    "系统工具",
                    "日常办公",
                    "社交通讯",
                    "文献与写作",
                    "文档",
                    "图片",
                    "压缩包",
                    "文件夹",
                    "视频",
                    "安装包",
                ],
            ),
            _ => ("选择卡片", &[]),
        };
        pop.title = title.into();
        pop.options = list.iter().map(|s| s.to_string()).collect();
        if t == Tool::Card {
            for g in self.lib.collect(&self.p)? {
                if !g.control() {
                    pop.options.push(g.name);
                }
            }
            for name in APP_GROUPS
                .iter()
                .chain(FILE_GROUPS.iter())
                .map(|s| s.to_string())
                .chain(self.p.custom.iter().cloned())
            {
                if !pop.options.contains(&name) {
                    pop.options.push(name);
                }
            }
        }
        Ok(())
    }
    pub(super) fn choose_layout(&mut self, t: Tool, n: usize, name: String) {
        let d = &mut self.p.view_mut().display;
        match t {
            Tool::Card => self.card = name,
            Tool::Pattern => d.mode = n as u8,
            Tool::Dock => {
                if d.dock != n as u8 {
                    d.dock = n as u8;
                    if n == 1 || n == 2 {
                        d.widgets.clear();
                    }
                }
            }
            Tool::Mode | Tool::Width => {
                let map = if t == Tool::Mode {
                    &mut d.groups
                } else {
                    &mut d.widths
                };
                if n == 0 {
                    map.remove(&self.card);
                } else {
                    map.insert(self.card.clone(), n as u8);
                }
            }
            Tool::Icon => {
                if n == 0 {
                    d.icons.remove(&self.card);
                } else {
                    d.icons.insert(self.card.clone(), name);
                }
            }
            _ => {}
        }
    }
    pub(super) fn preview_plan(&self, style: &crate::layout::Style) -> DResult<Plan> {
        let map = screens::read()?;
        let groups = self.lib.collect(&self.p)?;
        let a = layout::plan(&groups, &self.p, &self.lib, style, &map)?;
        let items = groups
            .into_iter()
            .zip(a)
            .map(|(g, (_, pos))| {
                (
                    if g.control() {
                        "天气与场景".into()
                    } else {
                        g.name
                    },
                    pos,
                )
            })
            .collect();
        Ok(Plan {
            map,
            items,
            restore: false,
        })
    }
}
pub(super) fn preview(ui: &mut Ui<'_>, plan: &Plan, w: f32, h: f32) {
    let p = ui.p;
    ui.h.clear();
    p.fill(r(0., 0., w, h), 0., 0xf4f7fb, 1.);
    p.text(
        if plan.restore {
            "备份预览"
        } else {
            "布局预览"
        },
        r(24., 15., 180., 34.),
        20.,
        INK,
        true,
        false,
    );
    p.text(
        if plan.restore {
            "确认应用将替换全部场景和外观，关闭联网天气，原配置会自动备份。"
        } else {
            "灰色区域为外部挂件，实际大小随屏幕和缩放调整。"
        },
        r(24., 53., w - 50., 24.),
        12.,
        MUTED,
        false,
        false,
    );
    let mut displays = plan.map.list.iter().enumerate().collect::<Vec<_>>();
    displays.sort_by_key(|(_, m)| m.x);
    let scale = ((w - 52. - 14. * displays.len() as f32)
        / displays.iter().map(|(_, m)| m.w).sum::<f32>())
    .min((h - 190.) / displays.iter().map(|(_, m)| m.h).fold(1., f32::max));
    let mut x = 24.;
    for (i, m) in displays {
        let y = 95. + (h - 190. - m.h * scale) / 2.;
        let screen = r(x, y, m.w * scale, m.h * scale);
        p.fill(screen, 7., 0xdbe5f1, 1.);
        let rect = |a: Rect| r(x + a.x * scale, y + a.y * scale, a.w * scale, a.h * scale);
        for (j, b) in &plan.map.reserved {
            if i == *j {
                p.fill(rect(*b), 3., 0x96a5b7, 1.);
            }
        }
        for (title, pos) in &plan.items {
            if pos.monitor != i {
                continue;
            }
            let cell = rect(pos.b);
            p.fill(cell, 3., WHITE, 1.);
            p.stroke(cell, 3., 0x8bb1e2, 1., 1.);
            p.text(
                title,
                cell.pad(1.),
                11f32.min(cell.h * 0.7),
                INK,
                true,
                true,
            );
        }
        p.text(
            if m.primary { "主屏" } else { "副屏" },
            r(x, screen.bottom() + 2., screen.w, 25.),
            12.,
            MUTED,
            true,
            true,
        );
        x += screen.w + 14.;
    }
    ui.button(r(24., h - 55., 105., 34.), Cmd::Cancel, "返回设置", 0);
    ui.button(r(w - 190., h - 55., 166., 34.), Cmd::Apply, "应用到桌面", 2);
}
pub(super) fn draw(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32) {
    let p = ui.p;
    let d = &m.p.view().display;
    p.text("布局与挂件", r(22., 12., 160., 34.), 20., INK, true, false);
    p.text(
        &m.p.view().name,
        r(188., 15., w - 370., 30.),
        13.,
        MUTED,
        true,
        false,
    );
    ui.button(
        r(w - 168., 14., 146., 32.),
        Cmd::Tool(Tool::ResetLayout),
        "恢复自动排列",
        0,
    );
    let gap = ((h - 139.) / 4.).clamp(74., 104.);
    for (j, (title, note)) in [
        (
            "显示器与默认排列",
            "手动位置优先。恢复自动排列后采用默认布局。",
        ),
        ("外部挂件", "滴答 6×2，额度 3×2。拖动松手后记忆位置。"),
        ("卡片与图标", "选择要调整的分类。"),
        ("排版与尺寸", "小分组至少两项，独立卡片按组拆开。"),
    ]
    .iter()
    .enumerate()
    {
        let y = 57. + j as f32 * gap;
        let b = r(22., y, w - 44., gap - 7.);
        p.fill(b, 9., WHITE, 1.);
        p.stroke(b, 9., 0xe0e7f1, 1., 1.);
        p.text(title, r(39., y + 6., 200., 25.), 14., INK, true, false);
        p.text(
            note,
            r(39., y + 30., w - 354., b.h - 33.),
            11.5,
            MUTED,
            false,
            false,
        );
        let (a, al, z, zl) = match j {
            0 => (
                Tool::Split,
                if d.single {
                    "仅主屏"
                } else {
                    "双屏分区"
                }
                .to_string(),
                Tool::Pattern,
                label(d, &m.card, Tool::Pattern),
            ),
            1 => (
                Tool::ResetDock,
                "忘记挂件位置".into(),
                Tool::Dock,
                label(d, &m.card, Tool::Dock),
            ),
            2 => (
                Tool::Card,
                m.card.clone(),
                Tool::Icon,
                format!("图标 · {}", label(d, &m.card, Tool::Icon)),
            ),
            _ => (
                Tool::Mode,
                label(d, &m.card, Tool::Mode),
                Tool::Width,
                label(d, &m.card, Tool::Width),
            ),
        };
        ui.button(r(w - 306., b.cy() - 17., 128., 34.), Cmd::Tool(a), &al, 1);
        ui.button(r(w - 168., b.cy() - 17., 130., 34.), Cmd::Tool(z), &zl, 0);
    }
    ui.button(
        r(22., h - 59., 170., 36.),
        Cmd::Tool(Tool::Bar),
        if d.hide_bar {
            "显示天气与场景栏"
        } else {
            "隐藏天气与场景栏"
        },
        0,
    );
    ui.button(r(w - 314., h - 59., 112., 36.), Cmd::Preview, "预览布局", 1);
    ui.button(
        r(w - 192., h - 59., 170., 36.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已应用"
        } else {
            "应用到桌面"
        },
        2,
    );
}

pub(super) fn backup(s: &mut State, cmd: Cmd) -> DResult<()> {
    use crate::desktop::{apply, backup, discover};
    let m = s.manager.as_mut().ok_or("请先打开设置")?;
    if cmd == Cmd::Export {
        if let Some(path) = discover::dialog("save")? {
            backup::export(std::path::Path::new(&path), &m.p, &s.style)?;
            s.saved = Some(true);
        }
    } else if cmd == Cmd::Import {
        if let Some(path) = discover::dialog("open")? {
            let (p, style) = backup::import(std::path::Path::new(&path))?;
            let mut draft = m.clone();
            draft.p = p.clone();
            let mut plan = draft.preview_plan(&style)?;
            plan.restore = true;
            m.restoring = Some((p, style, Prefs::read()?));
            m.preview = Some(plan);
        }
    } else if let Some((p, style, old)) = &m.restoring {
        if &Prefs::read()? != old {
            return Err("预览后桌面设置已变化，请重新导入。".into());
        }
        backup::before_change()?;
        backup::save(p, style)?;
        s.style = style.clone();
        m.base_style = style.clone();
        m.p = p.clone();
        m.base = p.clone();
        m.restoring = None;
        m.preview = None;
        m.offset = 0;
        apply()?;
        s.saved = Some(true);
    }
    Ok(())
}
