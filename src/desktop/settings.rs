//! Persistent settings navigation. All pages share one scene draft.
use super::*;
pub const RAIL: f32 = 204.;
const ITEMS: [(Cmd, &str, &str); 8] = [
    (
        Cmd::Open,
        "应用管理",
        "应用 程序 勾选 分类 待归入 游戏 Steam",
    ),
    (
        Cmd::Portable,
        "便携扫描",
        "便携扫描 游戏 绿色软件 自定义目录 启动路径 免安装",
    ),
    (
        Cmd::Files,
        "文件整理",
        "文件整理 规则 文件夹 下载 桌面 安装包 文档 自动分类",
    ),
    (
        Cmd::Layout,
        "布局与挂件",
        "布局与挂件 位置 吸附 双屏 宽度 图标 卡片 排版 预览",
    ),
    (Cmd::Browser, "文件浏览", "文件浏览 预览 本机 图片 下载"),
    (
        Cmd::Panel(Op::Open),
        "场景与天气",
        "场景与天气 城市 气温 新建 日常 娱乐",
    ),
    (
        Cmd::Appearance,
        "卡片外观",
        "卡片外观 颜色 圆角 字号 字体 透明度 图标 预览",
    ),
    (
        Cmd::System,
        "启动与系统",
        "启动与系统 备份 导入 导出 开机自启 自启动 自动启动 登录 后台 退出 还原 版本 关于 Windows",
    ),
];

fn symbol(p: &Painter, i: usize, x: f32, y: f32, c: u32) {
    let box_at = |a: f32, b: f32, w: f32, h: f32| p.stroke(r(x + a, y + b, w, h), 1.5, c, 1., 1.35);
    let line = |a: f32, b: f32, d: f32, e: f32| p.line(x + a, y + b, x + d, y + e, c, 1.35);
    match i {
        0 => {
            for a in [-7., 1.] {
                for b in [-7., 1.] {
                    box_at(a, b, 6., 6.);
                }
            }
        }
        1 => {
            box_at(-7.5, -4., 15., 10.);
            p.polyline(
                &[
                    (x - 7.5, y - 3.),
                    (x - 7.5, y - 6.5),
                    (x - 2., y - 6.5),
                    (x + 1., y - 4.),
                ],
                c,
                1.35,
            );
        }
        2 => {
            box_at(-7., -7., 14., 14.);
            line(-7., -2.5, 7., -2.5);
            line(-2., -2.5, -2., 7.);
        }
        3 => {
            box_at(-7., -6., 14., 10.);
            line(0., 4., 0., 7.);
            line(-4., 7., 4., 7.);
            line(-3., -1., 3., -1.);
        }
        4 => {
            p.ring(x, y, 7.2, c, 1.35);
            for (a, b) in [(-3., -1.), (0., -4.), (3., -1.)] {
                p.disk(x + a, y + b, 1.15, c, 1.);
            }
            p.disk(x, y + 4., 2., c, 1.);
        }
        _ => {
            for (a, b) in [(-5., -2.), (0., 3.), (5., -3.)] {
                line(-7., a, b - 2., a);
                line(b + 2., a, 7., a);
                p.ring(x + b, y + a, 1.8, c, 1.25);
            }
        }
    }
}
pub fn rail(p: &Painter, s: &State, h: f32, hits: &mut Hits) {
    let Some(m) = s.manager.as_ref() else { return };
    let locked = m.preview.is_some()
        || m.popup.is_some()
        || m.replace.is_some()
        || m.panel.edit.is_some()
        || m.panel.remove
        || s.menu;
    let active = if !s.managing {
        if s.browsing {
            Cmd::Browser
        } else {
            Cmd::Appearance
        }
    } else if m.panel.visible {
        Cmd::Panel(Op::Open)
    } else {
        m.extra.unwrap_or(Cmd::Open)
    };
    p.fill(r(0., 0., RAIL, h), 0., 0xf7f9fc, 1.);
    p.fill(r(RAIL - 1., 0., 1., h), 0., 0xdfe5ee, 1.);
    p.text("设置", r(21., 14., 152., 34.), 21., 0x192739, true, false);
    let search = r(14., 62., RAIL - 28., 32.);
    p.fill(search, 6., WHITE, 1.);
    p.stroke(search, 6., if m.nav_edit { BLUE } else { 0xd5dde7 }, 1., 1.);
    p.ring(30., 77., 4.6, MUTED, 1.3);
    p.line(33., 80., 37., 84., MUTED, 1.3);
    p.text(
        if m.nav_query.is_empty() {
            "搜索设置"
        } else {
            &m.nav_query
        },
        r(44., 62., 118., 32.),
        12.5,
        if m.nav_query.is_empty() { MUTED } else { INK },
        false,
        false,
    );
    let mut add = |cmd: Cmd, b: Rect| {
        let ac = Action::Apps(cmd);
        if !locked {
            hits.push((ac, b));
            if s.focus == Some(ac) {
                p.stroke(b.pad(1.), 5., BLUE, 1., 1.);
            }
        }
    };
    add(Cmd::Search, search);
    if !m.nav_query.is_empty() {
        let b = r(RAIL - 42., 64., 26., 28.);
        p.text("×", b, 16., MUTED, false, true);
        add(Cmd::ClearSearch, b);
    }
    let mut y = 103.;
    let pitch = ((h - 178.) / 8.).min(41.);
    let query = m.nav_query.trim().to_lowercase();
    for (i, (cmd, title, keywords)) in ITEMS.iter().enumerate() {
        if !keywords.to_lowercase().contains(&query) {
            continue;
        }
        let b = r(10., y, RAIL - 20., pitch - 3.);
        let selected = active == *cmd;
        let hot = s.hover == Some(Action::Apps(*cmd));
        if selected || hot {
            p.fill(b, 6., if selected { 0xe1ebf8 } else { 0xecf1f7 }, 1.);
        }
        if selected {
            p.fill(r(10., b.cy() - 10., 3., 20.), 1.5, BLUE, 1.);
        }
        let c = if selected { 0x1557ac } else { 0x2b394c };
        if *cmd == Cmd::Portable {
            p.ring(30., b.cy() - 1., 5.6, c, 1.5);
            p.line(34., b.cy() + 3., 39., b.cy() + 8., c, 1.5);
            p.line(27., b.cy() - 1., 33., b.cy() - 1., c, 1.25);
            p.line(30., b.cy() - 4., 30., b.cy() + 2., c, 1.25);
        } else {
            symbol(p, i.saturating_sub(1), 32., b.cy(), c);
        }
        p.text(
            title,
            r(53., y, RAIL - 67., pitch - 3.),
            13.5,
            c,
            selected,
            false,
        );
        add(*cmd, b);
        y += pitch;
    }
    if y == 103. {
        p.text(
            "未找到相关设置",
            r(22., 110., 150., 34.),
            12.,
            MUTED,
            false,
            false,
        );
    }
    p.fill(r(18., h - 69., RAIL - 36., 1.), 0., 0xe0e6ef, 1.);
    let running = crate::desktop::active();
    p.disk(
        26.,
        h - 43.,
        4.,
        if running { 0x24916a } else { 0x8a98ad },
        1.,
    );
    p.text(
        if running {
            "桌面运行中"
        } else {
            "桌面未启用"
        },
        r(39., h - 55., 150., 24.),
        12.,
        INK,
        true,
        false,
    );
    p.text(
        concat!("GridDesk  ", env!("CARGO_PKG_VERSION")),
        r(22., h - 33., RAIL - 28., 21.),
        11.,
        MUTED,
        false,
        false,
    );
}
fn toggle(ui: &mut Ui<'_>, cmd: Cmd, b: Rect, on: bool) {
    let ac = Action::Apps(cmd);
    let p = ui.p;
    let x = b.right() - 49.;
    let cy = b.cy();
    let hot = ui.s.hover == Some(ac);
    p.text(
        if on { "开" } else { "关" },
        r(x - 28., cy - 13., 24., 26.),
        12.,
        MUTED,
        false,
        true,
    );
    let track = r(x, cy - 10., 39., 20.);
    if on {
        p.fill(track, 10., if hot { 0x164fac } else { BLUE }, 1.);
    } else {
        p.fill(track, 10., if hot { 0xe4eaf1 } else { 0xf6f8fb }, 1.);
        p.stroke(track, 10., 0x8090a4, 1., 1.);
    }
    p.disk(
        x + if on { 29. } else { 10. },
        cy,
        6.5,
        if on { WHITE } else { 0x57677c },
        1.,
    );
    ui.h.push((ac, b));
}
pub(super) fn login(ui: &mut Ui<'_>, m: &Manager, b: Rect) {
    let msg = match m.login {
        startup::State::Other => "旧版自启",
        startup::State::Unknown => "无法读取",
        _ => "开机自启",
    };
    ui.p.text(msg, r(b.x, b.y, b.w - 73., b.h), 12., INK, false, false);
    toggle(ui, Cmd::AutoStart, b, m.login == startup::State::On);
}
pub(super) fn details(ui: &mut Ui<'_>, m: &Manager, w: f32, h: f32, _page: Cmd) {
    let p = ui.p;
    let paused = session::paused();
    let running = crate::desktop::active();
    p.text("启动与系统", r(23., 12., 174., 33.), 21., INK, true, false);
    p.text(
        concat!("GridDesk  ", env!("CARGO_PKG_VERSION")),
        r(w - 214., 13., 195., 32.),
        12.,
        MUTED,
        false,
        true,
    );
    let gap = ((h - 138.) / 4.).clamp(77., 102.);
    let row = |i: usize, title: &str, desc: &str| {
        let y = 57. + i as f32 * gap;
        let b = r(22., y, w - 44., gap - 7.);
        p.fill(b, 9., WHITE, 1.);
        p.stroke(b, 9., 0xdfe5ee, 1., 1.);
        symbol(p, i, 48., b.cy(), MUTED);
        p.text(title, r(69., y + 9., w - 330., 22.), 14., INK, true, false);
        p.text(
            desc,
            r(69., y + 33., w - 324., 28.),
            11.5,
            MUTED,
            false,
            false,
        );
        b.cy() - 16.
    };
    let y = row(0, "开机自启", "登录后在后台恢复卡片，开关立即生效。");
    toggle(
        ui,
        Cmd::AutoStart,
        r(w - 154., y, 111., 32.),
        m.login == startup::State::On,
    );
    let y = row(1, "登录时显示", "可指定固定场景，或继续使用上一次的场景。");
    let label =
        m.p.views
            .iter()
            .find(|v| Some(v.key) == m.p.login_scene)
            .map_or("上次使用", |v| v.name.as_str());
    ui.button(r(w - 201., y, 163., 32.), Cmd::Tool(Tool::Login), label, 1);
    let y = row(
        2,
        "桌面卡片",
        if paused {
            "已暂停，恢复后将使用保存的布局。"
        } else {
            "暂停后还原系统桌面，保留托盘入口。"
        },
    );
    if running || paused {
        ui.button(
            r(w - 257., y, 110., 32.),
            Cmd::Pause,
            if paused {
                "恢复卡片"
            } else {
                "暂停卡片"
            },
            1,
        );
        ui.button(r(w - 140., y, 102., 32.), Cmd::Restore, "退出并还原", 0);
    } else {
        ui.button(r(w - 185., y, 147., 32.), Cmd::Apply, "启用卡片", 1);
    }
    let y = row(
        3,
        "设置与布局备份",
        "仅导入可信备份。配置可能包含本地路径。",
    );
    ui.button(r(w - 257., y, 110., 32.), Cmd::Export, "导出配置", 0);
    ui.button(r(w - 140., y, 102., 32.), Cmd::Import, "导入预览", 1);
    p.text(
        "配置不包含原文件。导入前可以预览布局。",
        r(24., h - 57., w - 258., 35.),
        12.,
        MUTED,
        false,
        false,
    );
    ui.button(
        r(w - 191., h - 57., 169., 35.),
        Cmd::Apply,
        if ui.s.saved == Some(true) {
            "已保存"
        } else {
            "应用到桌面"
        },
        2,
    );
}
